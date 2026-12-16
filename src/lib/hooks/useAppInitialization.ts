import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import type { AudioDeviceLostPayload, FollowedReleasesFound, UsbDevice } from '$shared/types'
import type { appStore as AppStoreType } from '$lib/stores/app'
import type { libraryStore as LibraryStoreType } from '$lib/stores/library'
import type { tagsStore as TagsStoreType } from '$shared/stores/tags'
import type { playlistsStore as PlaylistsStoreType } from '$shared/stores/playlists'
import type { settingsStore as SettingsStoreType } from '$shared/stores/settings'
import type { devicesStore as DevicesStoreType } from '$lib/stores/devices'
import type { syncStore as SyncStoreType } from '$lib/stores/sync'
import type { toastStore as ToastStoreType } from '$shared/stores/toast'
import type { playerStore as PlayerStoreType } from '$shared/stores/player'
import { followStore } from '$shared/stores/follow'
import { collectionStore } from '$shared/stores/collection'
import { onUiZoomChanged } from '$shared/api/settings'
import { translate } from '$shared/i18n'
import { get } from 'svelte/store'

// =============================================================================
// Types
// =============================================================================

export interface AppInitConfig {
	stores: {
		appStore: typeof AppStoreType
		libraryStore: typeof LibraryStoreType
		tagsStore: typeof TagsStoreType
		playlistsStore: typeof PlaylistsStoreType
		settingsStore: typeof SettingsStoreType
		devicesStore: typeof DevicesStoreType
		syncStore: typeof SyncStoreType
		playerStore: typeof PlayerStoreType
	}
	toastStore: typeof ToastStoreType
	onExternalFileDrop: (audioPaths: string[]) => Promise<void>
	onDragStateChange: (isDragOver: boolean) => void
}

// =============================================================================
// Constants
// =============================================================================

const AUDIO_EXTENSIONS = ['mp3', 'wav', 'aiff', 'aif', 'flac', 'm4a', 'aac']

/** Whether the current native drag contains audio files. Used by the layout's dragover handler to control the OS drop cursor. */
export let hasAudioDrag = false

// =============================================================================
// Hook
// =============================================================================

/**
 * Initialize the application: load stores, set up drag-drop, and device listener.
 *
 * @returns Promise of cleanup function to remove all listeners
 */
export async function useAppInitialization(config: AppInitConfig): Promise<() => void> {
	const { stores, toastStore, onExternalFileDrop, onDragStateChange } = config
	const {
		appStore,
		libraryStore,
		tagsStore,
		playlistsStore,
		settingsStore,
		devicesStore,
		syncStore,
		playerStore,
	} = stores

	// Store unlisten functions
	let unlistenDevices: UnlistenFn | undefined
	let unlistenDragDrop: UnlistenFn | undefined
	let unlistenFollowed: UnlistenFn | undefined
	let unlistenCollection: UnlistenFn | undefined
	let unlistenArtworkReady: UnlistenFn | undefined
	let unlistenAudioOutputLost: UnlistenFn | undefined
	let unlistenAudioDevices: UnlistenFn | undefined
	let unlistenUiZoom: UnlistenFn | undefined

	// Load all stores in parallel
	await Promise.all([
		appStore.load(),
		libraryStore.loadTracks(),
		libraryStore.loadMusicLibraryFolder(),
		tagsStore.load(),
		playlistsStore.load(),
		settingsStore.load(),
		devicesStore.loadDevices(),
		followStore.load(),
		collectionStore.load(),
	])

	// Set up Tauri's native drag-drop event listener for external file drops
	// This uses Tauri's onDragDropEvent API which provides file paths directly
	async function setupDragDrop(): Promise<void> {
		const webview = getCurrentWebview()

		unlistenDragDrop = await webview.onDragDropEvent((event) => {
			const { type } = event.payload

			if (type === 'enter') {
				const paths = event.payload.paths
				hasAudioDrag = !!paths?.some((p) => {
					const ext = p.split('.').pop()?.toLowerCase()
					return ext && AUDIO_EXTENSIONS.includes(ext)
				})
				if (hasAudioDrag) {
					onDragStateChange(true)
				}
			} else if (type === 'leave') {
				hasAudioDrag = false
				onDragStateChange(false)
			} else if (type === 'drop') {
				hasAudioDrag = false
				onDragStateChange(false)

				// File paths are provided directly by Tauri
				const paths = event.payload.paths
				if (!paths || paths.length === 0) return

				// Filter for audio files
				const audioPaths = paths.filter((p) => {
					const ext = p.split('.').pop()?.toLowerCase()
					return ext && AUDIO_EXTENSIONS.includes(ext)
				})

				if (audioPaths.length > 0) {
					onExternalFileDrop(audioPaths)
				}
			}
			// 'over' events are ignored - we don't need position tracking for now
		})
	}

	// Set up device change listener
	async function setupDeviceListener(): Promise<void> {
		unlistenDevices = await listen<UsbDevice[]>('devices-changed', (event) => {
			const previousDevices = devicesStore.getDevices()
			const newDevices = event.payload
			const reformattingId = devicesStore.getReformattingDeviceId()

			// Get ignored device IDs from settings
			let ignoredIds: string[] = []
			settingsStore.subscribe((state) => {
				ignoredIds = state.ignoredDeviceIds
			})()

			// Detect new devices (connected)
			const prevIds = new Set(previousDevices.map((d) => d.id))
			for (const device of newDevices) {
				if (!prevIds.has(device.id)) {
					// Skip toast and auto-sync for ignored devices
					if (ignoredIds.includes(device.id)) {
						continue
					}

					// Suppress toast if a reformat is in progress
					if (!reformattingId) {
						toastStore.info(get(translate)('toast.deviceConnected', { values: { name: device.name } }))
					}

					// Trigger auto-sync on device connected (if enabled)
					syncStore.onDeviceConnected(device)
				}
			}

			// Detect removed devices (disconnected)
			const newIds = new Set(newDevices.map((d) => d.id))
			for (const device of previousDevices) {
				if (!newIds.has(device.id)) {
					// Skip toast for ignored devices
					if (ignoredIds.includes(device.id)) {
						continue
					}

					// Suppress toast if this device is being reformatted
					if (reformattingId !== device.id) {
						toastStore.info(get(translate)('toast.deviceDisconnected', { values: { name: device.name } }))
					}
				}
			}

			devicesStore.setDevices(newDevices)
		})
	}

	// Set up followed-releases listener: a background check surfaced new releases.
	async function setupFollowedReleasesListener(): Promise<void> {
		unlistenFollowed = await listen<FollowedReleasesFound>('followed-releases-found', (event) => {
			followStore.applyAggregate(event.payload)
		})
	}

	// Collection-changed listener: link/unlink/refresh landed new purchase data (locally or
	// from a background sweep) — refresh accounts, items, and the derived ownership badges.
	async function setupCollectionListener(): Promise<void> {
		unlistenCollection = await listen('collection-changed', () => {
			void collectionStore.refresh()
		})
	}

	// Artwork-ready listener: the background artwork worker finished a deferred thumbnail, so
	// patch the track row in place instead of refetching the whole library.
	async function setupArtworkReadyListener(): Promise<void> {
		unlistenArtworkReady = await listen<{ track_id: string; artwork_path: string }>(
			'library-artwork-ready',
			(event) => {
				libraryStore.updateTrackArtwork(event.payload.track_id, event.payload.artwork_path)
			}
		)
	}


	// Audio output listeners: the backend pauses library playback when the output device it was
	// playing on disappears (Bluetooth headphones powering off, interface unplugged) and rebuilds
	// the stream on the new default, so we mirror the paused state rather than follow the user's
	// headphones out onto the built-in speakers.
	async function setupAudioOutputListener(): Promise<void> {
		unlistenAudioOutputLost = await listen<AudioDeviceLostPayload>('audio-output-device-lost', (event) => {
			const { wasPlaying, lostDevice, newDevice, playbackState } = event.payload

			playerStore.applyExternalPause(playbackState)
			void settingsStore.refreshAudioDevices()

			// Silent when we were already paused — nothing the user could hear changed.
			if (wasPlaying) {
				toastStore.info(
					get(translate)('toast.audioDeviceDisconnected', {
						values: { name: lostDevice ?? get(translate)('common.unknown') },
					})
				)
			}
			if (!newDevice) {
				console.warn('[audio] no output device available after disconnect')
			}
		})

		unlistenAudioDevices = await listen('audio-devices-changed', () => {
			void settingsStore.refreshAudioDevices()
		})
	}

	// Native View → Zoom In / Out / Actual Size are handled in Rust; mirror the result here
	async function setupUiZoomListener(): Promise<void> {
		unlistenUiZoom = await onUiZoomChanged((level) => {
			settingsStore.syncUiZoom(level)
		})
	}

	// Initialize listeners
	await setupDragDrop()
	await setupDeviceListener()
	await setupAudioOutputListener()
	await setupFollowedReleasesListener()
	await setupCollectionListener()
	await setupArtworkReadyListener()
	await setupUiZoomListener()

	// Return cleanup function
	return () => {
		unlistenDragDrop?.()
		unlistenDevices?.()
		unlistenFollowed?.()
		unlistenCollection?.()
		unlistenArtworkReady?.()
		unlistenAudioOutputLost?.()
		unlistenAudioDevices?.()
		unlistenUiZoom?.()
	}
}
