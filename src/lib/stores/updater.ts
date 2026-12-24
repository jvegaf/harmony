import { writable, derived, get } from 'svelte/store'
import type { Update } from '@tauri-apps/plugin-updater'
import { getVersion } from '@tauri-apps/api/app'
import { checkForUpdate, relaunch } from '$shared/api/updater'
import { changelogBetween, type ChangelogSection } from '$shared/utils/changelog'
import { appVersion, isDev } from '$lib/stores/app'
import { toastStore } from '$shared/stores/toast'
import { translate } from '$shared/i18n'

/** Updater feature gate — enabled against the release channel configured in tauri.conf.json. */
export const UPDATER_ENABLED = true

/** Static release body placeholder used before real release notes were published. */
export const GENERIC_RELEASE_BODY = 'See the assets to download this version and install.'

/** Bounded timeout for the best-effort changelog fetch so notesLoading cannot hang. */
export const CHANGELOG_FETCH_TIMEOUT_MS = 10_000

// =============================================================================
// Types
// =============================================================================

type UpdaterStatus = 'idle' | 'checking' | 'available' | 'downloading' | 'installing' | 'upToDate' | 'error'

interface UpdaterState {
	status: UpdaterStatus
	update: Update | null
	version: string | null
	body: string | null
	notes: ChangelogSection[] | null
	notesLoading: boolean
	notesError: string | null
	installedVersion: string | null
	progress: number
	error: string | null
	dismissed: boolean
}

// =============================================================================
// State
// =============================================================================

const initialState: UpdaterState = {
	status: 'idle',
	update: null,
	version: null,
	body: null,
	notes: null,
	notesLoading: false,
	notesError: null,
	installedVersion: null,
	progress: 0,
	error: null,
	dismissed: false,
}

/**
 * Resolve the installed version: prefer the loaded app store value, then Tauri's getVersion().
 * Returns null outside Tauri so notes fetching is skipped without breaking the update flow.
 */
async function resolveInstalledVersion(): Promise<string | null> {
	const fromStore = get(appVersion)
	if (fromStore && /^\d+\.\d+\.\d+/.test(fromStore) && fromStore !== '0.0.0') return fromStore

	try {
		return (await getVersion()) || null
	} catch {
		return null
	}
}

// =============================================================================
// Store
// =============================================================================

function createUpdaterStore() {
	const { subscribe, set, update } = writable<UpdaterState>(initialState)
	let notesRequestId = 0
	let activeNotesController: AbortController | null = null

	function invalidateNotesFetch() {
		notesRequestId++
		activeNotesController?.abort()
		activeNotesController = null
	}

	async function loadChangelogNotes(targetVersion: string, currentVersion: string, requestId: number) {
		if (requestId !== notesRequestId) return
		const url = `https://raw.githubusercontent.com/jvegaf/harmony/v${targetVersion}/CHANGELOG.md`
		const controller = new AbortController()
		activeNotesController = controller
		let timedOut = false
		const timeoutId = setTimeout(() => {
			timedOut = true
			controller.abort()
			if (requestId !== notesRequestId) return
			update((s) => ({
				...s,
				notes: null,
				notesLoading: false,
				notesError: 'Changelog request timed out',
			}))
		}, CHANGELOG_FETCH_TIMEOUT_MS)
		const cleanup = () => {
			clearTimeout(timeoutId)
			controller.signal.removeEventListener('abort', cleanup)
			if (activeNotesController === controller) activeNotesController = null
		}
		controller.signal.addEventListener('abort', cleanup, { once: true })

		try {
			const response = await fetch(url, { signal: controller.signal })
			if (requestId !== notesRequestId) return
			if (!response.ok) throw new Error(`HTTP ${response.status}`)
			const sections = changelogBetween(await response.text(), currentVersion, targetVersion)
			if (requestId !== notesRequestId) return
			update((s) => ({
				...s,
				notes: sections.length > 0 ? sections : null,
				notesLoading: false,
				notesError: null,
			}))
		} catch (error) {
			if (requestId !== notesRequestId || timedOut) return
			update((s) => ({
				...s,
				notes: null,
				notesLoading: false,
				notesError: error instanceof Error ? error.message : String(error),
			}))
		} finally {
			cleanup()
		}
	}

	return {
		subscribe,

		async check(silent = false) {
			// Block automatic (silent) checks in dev — manual clicks still work
			if (get(isDev) && silent) return

			const current = get({ subscribe })
			if (current.status === 'checking') return

			update((s) => ({ ...s, status: 'checking', error: null, notesLoading: false }))
			invalidateNotesFetch()

			try {
				const result = await checkForUpdate()

				if (result) {
					const currentVersion = get(appVersion)
					if (result.version === currentVersion) {
						update((s) => ({ ...s, status: 'upToDate', update: null }))
						return
					}

					const newVersion = result.version
					const requestId = ++notesRequestId
					update((s) => ({
						...s,
						status: 'available',
						update: result,
						version: newVersion,
						body: result.body ?? null,
						notes: null,
						notesLoading: true,
						notesError: null,
						installedVersion: currentVersion !== '0.0.0' ? currentVersion : null,
						// Reset dismissed if a different version is now available
						dismissed: s.version === newVersion ? s.dismissed : false,
					}))

					// Notes are best-effort and never block install or change the check status.
					void (async () => {
						const installed = await resolveInstalledVersion()
						if (requestId !== notesRequestId) return
						update((s) => ({ ...s, installedVersion: installed }))
						if (installed) {
							await loadChangelogNotes(newVersion, installed, requestId)
						} else {
							update((s) => ({ ...s, notesLoading: false }))
						}
					})()
				} else {
					update((s) => ({ ...s, status: 'upToDate', update: null }))
				}
			} catch (error) {
				const message = error instanceof Error ? error.message : String(error)
				update((s) => ({ ...s, status: 'error', error: message }))
				if (!silent) {
					toastStore.error(get(translate)('errors.updateCheckFailed'))
				}
			}
		},

		async install() {
			const current = get({ subscribe })
			if (!current.update) return

			update((s) => ({ ...s, status: 'downloading', progress: 0, error: null }))

			try {
				let contentLength = 0
				let downloaded = 0

				await current.update.downloadAndInstall((event) => {
					switch (event.event) {
						case 'Started':
							contentLength = event.data.contentLength ?? 0
							break
						case 'Progress':
							downloaded += event.data.chunkLength
							if (contentLength > 0) {
								const progress = Math.round((downloaded / contentLength) * 100)
								update((s) => ({ ...s, progress }))
							}
							break
						case 'Finished':
							update((s) => ({ ...s, status: 'installing', progress: 100 }))
							break
					}
				})

				await relaunch()
			} catch (error) {
				const message = error instanceof Error ? error.message : String(error)
				update((s) => ({ ...s, status: 'error', error: message }))
				toastStore.error(get(translate)('errors.updateInstallFailed'))
			}
		},

		dismiss() {
			update((s) => ({ ...s, dismissed: true }))
		},

		reset() {
			invalidateNotesFetch()
			set(initialState)
		},
	}
}

export const updaterStore = createUpdaterStore()

// =============================================================================
// Derived Stores
// =============================================================================

export const updateStatus = derived(updaterStore, ($s) => $s.status)

export const updateAvailable = derived(updaterStore, ($s) => $s.status === 'available' && !$s.dismissed)

/** Non-generic release body from the update manifest, kept as the notes fallback. */
export const releaseNotesBody = derived(updaterStore, ($s) => {
	const body = $s.body?.trim() ?? ''
	return body && body !== GENERIC_RELEASE_BODY ? $s.body : null
})
