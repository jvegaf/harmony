import { writable, derived, get } from 'svelte/store'
import { dedupe } from '../utils/stores'
import type { Track, PlaybackState } from '../types'
import * as playerApi from '../api/player'
import * as playbackQueue from './playbackQueue'
import type { RepeatMode } from './playbackQueue'
import { translate } from '../i18n'
import {
	getStoredNumber,
	setStoredNumber,
	getStoredString,
	setStoredString,
	getStoredBoolean,
	setStoredBoolean,
} from '../utils/storage'

export type { RepeatMode } from './playbackQueue'

const REPEAT_CYCLE: RepeatMode[] = ['off', 'track', 'release', 'context']

interface PlayerState {
	currentTrack: Track | null
	playbackState: PlaybackState
	error: string | null
	isMuted: boolean
	volumeBeforeMute: number
	shuffleEnabled: boolean
	repeatMode: RepeatMode
}

const initialPlaybackState: PlaybackState = {
	is_playing: false,
	position_ms: getStoredNumber('player.positionMs', 0),
	duration_ms: getStoredNumber('player.durationMs', 0),
	volume: getStoredNumber('player.volume', 1.0),
	speed: getStoredNumber('player.speed', 1.0),
	current_track_id: null,
	current_track_path: null,
}

const restoredTrackId = getStoredString('player.trackId', '')

const initialState: PlayerState = {
	currentTrack: null,
	playbackState: initialPlaybackState,
	error: null,
	isMuted: getStoredBoolean('player.isMuted', false),
	volumeBeforeMute: getStoredNumber('player.volumeBeforeMute', 1.0),
	shuffleEnabled: getStoredBoolean('player.shuffleEnabled', false),
	repeatMode: getStoredString<RepeatMode>('player.repeatMode', 'off', ['off', 'track', 'release', 'context']),
}

export const PREVIOUS_RESTART_THRESHOLD_MS = 3000

function createPlayerStore() {
	const { subscribe, set, update } = writable<PlayerState>(initialState)

	let positionInterval: ReturnType<typeof setInterval> | null = null
	let onTrackEndCallback: (() => void) | null = null
	let onTrackMissing: ((trackId: string) => void) | null = null
	let isRestoredFromStorage = false
	let lastPositionWriteTime = 0

	playbackQueue.initShuffle(initialState.shuffleEnabled)
	playbackQueue.initRepeatMode(initialState.repeatMode)

	function persistPosition(positionMs: number) {
		const now = Date.now()
		if (now - lastPositionWriteTime >= 1000) {
			setStoredNumber('player.positionMs', positionMs)
			lastPositionWriteTime = now
		}
	}

	function persistPositionImmediate(positionMs: number) {
		setStoredNumber('player.positionMs', positionMs)
		lastPositionWriteTime = Date.now()
	}

	function getState(): PlayerState {
		let state: PlayerState = initialState
		const unsub = subscribe((s) => (state = s))
		unsub()
		return state
	}

	function stopPositionTracking() {
		if (positionInterval) {
			clearInterval(positionInterval)
			positionInterval = null
		}
	}

	async function restartLibraryTrack(track: Track) {
		stopPositionTracking()
		try {
			const playbackState = await playerApi.playTrack(track.id)
			persistPositionImmediate(0)
			update((s) => ({ ...s, playbackState, error: null }))
			startPositionTracking()
		} catch {
			onTrackEndCallback?.()
		}
	}

	function startPositionTracking() {
		stopPositionTracking()
		positionInterval = setInterval(() => {
			update((state) => {
				if (state.playbackState.is_playing) {
					const speed = state.playbackState.speed ?? 1.0
					const newPosition = Math.min(
						state.playbackState.position_ms + Math.round(100 * speed),
						state.playbackState.duration_ms
					)
					if (newPosition >= state.playbackState.duration_ms && state.playbackState.duration_ms > 0) {
						if (state.repeatMode === 'track' && state.currentTrack) {
							const track = state.currentTrack
							setTimeout(() => void restartLibraryTrack(track), 0)
							return { ...state, playbackState: { ...state.playbackState, position_ms: 0 } }
						}
						setTimeout(() => {
							stopPositionTracking()
							onTrackEndCallback?.()
						}, 0)
						return {
							...state,
							playbackState: {
								...state.playbackState,
								position_ms: state.playbackState.duration_ms,
								is_playing: false,
							},
						}
					}
					persistPosition(newPosition)
					return { ...state, playbackState: { ...state.playbackState, position_ms: newPosition } }
				}
				return state
			})
		}, 100)
	}

	async function seek(positionMs: number) {
		persistPositionImmediate(positionMs)
		update((s) => ({ ...s, playbackState: { ...s.playbackState, position_ms: positionMs } }))
		try {
			const playbackState = await playerApi.seek(positionMs)
			update((s) => ({ ...s, playbackState, error: null }))
		} catch (error) {
			update((s) => ({ ...s, error: error instanceof Error ? error.message : 'Failed to seek' }))
		}
	}

	const store = {
		subscribe,

		async play(track: Track, context?: Track[]) {
			if (context) {
				playbackQueue.startLibrarySession(track, context)
			}
			try {
				const playbackState = await playerApi.playTrack(track.id)
				isRestoredFromStorage = false
				setStoredString('player.trackId', track.id)
				setStoredNumber('player.durationMs', playbackState.duration_ms)
				persistPositionImmediate(0)
				update((s) => ({
					...s,
					currentTrack: track,
					playbackState,
					error: null,
				}))
				startPositionTracking()
			} catch (error) {
				const errorMsg = error instanceof Error ? error.message : 'Failed to play track'
				if (errorMsg.toLowerCase().includes('file not found') || errorMsg.toLowerCase().includes('filenotfound')) {
					onTrackMissing?.(track.id)
				}
				update((s) => ({ ...s, error: errorMsg }))
			}
		},

		async pause() {
			try {
				const playbackState = await playerApi.pause()
				persistPositionImmediate(playbackState.position_ms)
				update((s) => ({ ...s, playbackState, error: null }))
				stopPositionTracking()
			} catch (error) {
				update((s) => ({ ...s, error: error instanceof Error ? error.message : 'Failed to pause' }))
			}
		},

		applyExternalPause(playbackState: PlaybackState) {
			stopPositionTracking()
			persistPositionImmediate(playbackState.position_ms)
			update((s) => ({ ...s, playbackState, error: null }))
		},

		async resume() {
			const state = getState()
			if (isRestoredFromStorage && state.currentTrack) {
				isRestoredFromStorage = false
				const restoredPosition = state.playbackState.position_ms
				try {
					await playerApi.setVolume(state.isMuted ? 0 : state.playbackState.volume)
					await playerApi.setSpeed(state.playbackState.speed)
					const playbackState = await playerApi.playTrack(state.currentTrack.id)
					if (restoredPosition > 0) {
						const seekedState = await playerApi.seek(restoredPosition)
						update((s) => ({ ...s, playbackState: seekedState, error: null }))
					} else {
						update((s) => ({ ...s, playbackState, error: null }))
					}
					startPositionTracking()
				} catch (error) {
					const errorMsg = error instanceof Error ? error.message : 'Failed to play track'
					if (errorMsg.toLowerCase().includes('file not found') || errorMsg.toLowerCase().includes('filenotfound')) {
						onTrackMissing?.(state.currentTrack.id)
					}
					update((s) => ({ ...s, error: errorMsg }))
				}
				return
			}
			try {
				const playbackState = await playerApi.resume()
				update((s) => ({ ...s, playbackState, error: null }))
				startPositionTracking()
			} catch (error) {
				update((s) => ({ ...s, error: error instanceof Error ? error.message : 'Failed to resume' }))
			}
		},

		async stop() {
			playbackQueue.clearAll()
			try {
				const playbackState = await playerApi.stop()
				isRestoredFromStorage = false
				setStoredString('player.trackId', '')
				setStoredNumber('player.positionMs', 0)
				setStoredNumber('player.durationMs', 0)
				update((s) => ({ ...s, currentTrack: null, playbackState, error: null }))
				stopPositionTracking()
			} catch (error) {
				update((s) => ({ ...s, error: error instanceof Error ? error.message : 'Failed to stop' }))
			}
		},

		async seek(positionMs: number) {
			await seek(positionMs)
		},

		async seekRelative(deltaMs: number) {
			const state = getState()
			const next = Math.max(0, Math.min(state.playbackState.duration_ms, state.playbackState.position_ms + deltaMs))
			await seek(next)
		},

		async setVolume(volume: number) {
			setStoredNumber('player.volume', volume)
			try {
				const playbackState = await playerApi.setVolume(volume)
				update((s) => ({ ...s, playbackState, error: null }))
			} catch (error) {
				update((s) => ({ ...s, error: error instanceof Error ? error.message : 'Failed to set volume' }))
			}
		},

		adjustVolume(delta: number) {
			const state = getState()
			const next = Math.max(0, Math.min(1, state.playbackState.volume + delta))
			void this.setVolume(next)
		},

		async setSpeed(speed: number) {
			setStoredNumber('player.speed', speed)
			update((s) => ({ ...s, playbackState: { ...s.playbackState, speed } }))
			try {
				const playbackState = await playerApi.setSpeed(speed)
				update((s) => ({ ...s, playbackState, error: null }))
			} catch (error) {
				update((s) => ({ ...s, error: error instanceof Error ? error.message : 'Failed to set speed' }))
			}
		},

		// No-op: preview speed commit removed.
		commitPreviewSpeed() {},

		async togglePlayPause() {
			const state = getState()
			if (state.playbackState.is_playing) await this.pause()
			else await this.resume()
		},

		async previousTrack(opts?: { skipRestartThreshold?: boolean }) {
			const state = getState()
			if (!state.currentTrack) return
			if (!opts?.skipRestartThreshold && state.playbackState.position_ms > PREVIOUS_RESTART_THRESHOLD_MS) {
				await seek(0)
				return
			}
			const pick = playbackQueue.advancePrev()
			if (pick?.kind === 'library') await this.play(pick.track)
			else await seek(0)
		},

		async nextTrack() {
			const pick = playbackQueue.advanceNext()
			if (pick?.kind === 'library') await this.play(pick.track)
		},

		toggleMute() {
			update((s) => {
				if (s.isMuted) {
					void this.setVolume(s.volumeBeforeMute || 1)
					return { ...s, isMuted: false }
				}
				const vol = s.playbackState.volume
				void this.setVolume(0)
				return { ...s, isMuted: true, volumeBeforeMute: vol }
			})
		},

		toggleShuffle() {
			const state = getState()
			const enabled = !state.shuffleEnabled
			setStoredBoolean('player.shuffleEnabled', enabled)
			playbackQueue.setShuffle(enabled)
			update((s) => ({ ...s, shuffleEnabled: enabled }))
		},

		setRepeatMode(mode: RepeatMode) {
			setStoredString('player.repeatMode', mode)
			playbackQueue.setRepeatMode(mode)
			update((s) => ({ ...s, repeatMode: mode }))
		},

		cycleRepeatMode() {
			const state = getState()
			const idx = REPEAT_CYCLE.indexOf(state.repeatMode)
			const next = REPEAT_CYCLE[(idx + 1) % REPEAT_CYCLE.length]
			this.setRepeatMode(next)
		},

		onTrackEnd(callback: (() => void) | null) {
			onTrackEndCallback = callback
		},

		setTrackMissingHandler(handler: ((trackId: string) => void) | null) {
			onTrackMissing = handler
		},

		// Compat no-ops for removed preview hooks.
		setPreviewPlayedHandler(_handler: ((releaseId: string) => void) | null) {},
		setNativeLikeChangedHandler(_handler: ((trackId: string, isLiked: boolean) => void) | null) {},

		async restoreTrack(trackOrTracks: Track | Track[]) {
			const track = Array.isArray(trackOrTracks)
				? (trackOrTracks.find((t) => t.id === restoredTrackId) ?? null)
				: trackOrTracks
			if (!track) return
			isRestoredFromStorage = true
			update((s) => ({
				...s,
				currentTrack: track,
				playbackState: {
					...s.playbackState,
					current_track_id: track.id,
					current_track_path: track.file_path,
				},
			}))
		},

		async restorePreview() {
			// Preview restore removed.
		},

		async init() {
			// No-op: library state is restored by restoreTrack.
		},

		reset() {
			stopPositionTracking()
			playbackQueue.clearAll()
			onTrackEndCallback = null
			isRestoredFromStorage = false
			setStoredString('player.trackId', '')
			setStoredNumber('player.positionMs', 0)
			setStoredNumber('player.durationMs', 0)
			set(initialState)
		},
	}

	return store
}

export const playerStore = createPlayerStore()

export const isPlaying = derived(playerStore, ($player) => $player.playbackState.is_playing)
export const currentTrack = dedupe(derived(playerStore, ($player) => $player.currentTrack))
export const playbackPosition = derived(playerStore, ($player) => $player.playbackState.position_ms)
export const playbackDuration = derived(playerStore, ($player) => $player.playbackState.duration_ms)
export const volume = derived(playerStore, ($player) => $player.playbackState.volume)
export const playbackProgress = derived(playerStore, ($player) => {
	const { position_ms, duration_ms } = $player.playbackState
	if (duration_ms === 0) return 0
	return (position_ms / duration_ms) * 100
})
export const isMuted = derived(playerStore, ($player) => $player.isMuted)
export const shuffleEnabled = derived(playerStore, ($player) => $player.shuffleEnabled)
export const repeatMode = derived(playerStore, ($player) => $player.repeatMode)
// Library-only now; kept for compat with existing imports.
export const playbackSource = writable<'library'>('library')
export const previewInfo = writable<null>(null)
export const previewReleaseId = writable<string | null>(null)
export const previewTrackIndex = writable(0)
export const previewLoading = writable<null | { releaseId: string; trackIndex: number }>(null)
export const previewLoadingReleaseId = derived(previewLoading, ($l) => $l?.releaseId ?? null)
export const playbackSpeed = derived(playerStore, ($player) => $player.playbackState.speed)
