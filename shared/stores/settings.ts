import { tick } from 'svelte'
import { writable, derived, get } from 'svelte/store'
import type {
	Theme,
	AccentColor,
	Font,
	AudioDevice,
	Language,
	KeyNotationFormat,
	LibraryOrganization,
	DateFormat,
	ExportFormat,
	BackupFrequency,
	FollowCheckCadence,
	AutoFollowOnImport,
	TracklistColumnPref,
	SearchEngineConfig,
	ShortcutBinding,
} from '../types'
import * as settingsApi from '../api/settings'
import {
	DEFAULT_SHORTCUT_BINDINGS,
	SHORTCUT_BARE_MODIFIER_KEYS,
	SHORTCUT_MODIFIER_ALIASES,
	SHORTCUT_NAMED_KEYS,
	SHORTCUT_SINGLE_PUNCTUATION,
} from '../types/generated/shortcuts'
import { defaultTracklistColumns, normalizeTracklistColumns } from '../utils/tracklistColumns'
import { rebuildMenu, type MenuTranslations } from '../api/app'
import { setLanguage as setI18nLanguage, translate } from '../i18n'
import { toastStore } from './toast'

// =============================================================================
// State
// =============================================================================

/** Desktop page-zoom ladder; must match `UI_ZOOM_LEVELS` in `src-tauri/src/services/ui_zoom.rs`. */
export const UI_ZOOM_LEVELS = [0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5] as const

interface SettingsState {
	theme: Theme
	accentColor: AccentColor
	font: Font
	resolvedTheme: 'light' | 'dark' // Actual theme after resolving 'system'
	audioDevice: string | null
	audioDevices: AudioDevice[]
	language: Language
	keyNotationFormat: KeyNotationFormat
	libraryOrganization: LibraryOrganization
	dateFormat: DateFormat
	exportFormat: ExportFormat
	autoAnalyzeOnImport: boolean
	autoSyncOnConnect: boolean
	autoSyncOnChange: boolean
	continuousPlayback: boolean
	autoFetchMetadata: boolean
	transferTagsOnImport: boolean
	removeReleaseAfterImport: boolean
	followCheckCadence: FollowCheckCadence
	collectionRefreshCadence: FollowCheckCadence
	autoFollowOnImport: AutoFollowOnImport
	releaseDayReminders: boolean
	newReleasesSummary: boolean
	ignoredDeviceIds: string[]
	tracklistColumns: TracklistColumnPref[]
	lastBackupAt: string | null
	backupFrequency: BackupFrequency
	lastBackupType: string | null
	hasCompletedOnboarding: boolean
	hasCompletedWizard: boolean
	uiZoom: number
	/** Auto-apply threshold (0.0-1.0); candidates at or above it apply without confirmation. */
	taggerAutoApplyThreshold: number
	/** Whether auto-apply is enabled; when false no candidate is auto-applied. */
	taggerAutoApplyEnabled: boolean
	/** Device-local per-provider tagger toggles; a missing entry means enabled. */
	taggerProvidersEnabled: Record<string, boolean>
	/** Tagger scoring weights as JSON string. */
	taggerWeights: string | null
	/** Whether duration is a hard filter when finding duplicates. */
	duplicateDurationEnabled: boolean
	/** Duration tolerance in seconds (1-10). */
	duplicateDurationToleranceSecs: number
	/** Minimum title/artist text similarity in percent (50-100). */
	duplicateSimilarityThreshold: number
	/** Device-local context-menu search engines (defaults plus user-added ones). */
	searchEngines: SearchEngineConfig[]
	/** Device-local configurable global shortcut bindings (defaults for every hook action). */
	shortcuts: ShortcutBinding[]
	loading: boolean
	error: string | null
}

const initialState: SettingsState = {
	theme: 'system',
	accentColor: 'blue',
	font: 'open-sans',
	resolvedTheme: 'dark',
	audioDevice: null,
	audioDevices: [],
	language: 'en',
	keyNotationFormat: 'openkey',
	libraryOrganization: 'date',
	dateFormat: 'locale',
	exportFormat: 'pdb',
	autoAnalyzeOnImport: true,
	autoSyncOnConnect: false,
	autoSyncOnChange: false,
	continuousPlayback: true,
	autoFetchMetadata: true,
	transferTagsOnImport: true,
	removeReleaseAfterImport: true,
	followCheckCadence: 'daily',
	collectionRefreshCadence: 'daily',
	autoFollowOnImport: 'off',
	releaseDayReminders: true,
	newReleasesSummary: true,
	ignoredDeviceIds: [],
	tracklistColumns: defaultTracklistColumns(),
	lastBackupAt: null,
	backupFrequency: 'monthly',
	lastBackupType: null,
	hasCompletedOnboarding: false,
	hasCompletedWizard: false,
	uiZoom: 1,
	taggerAutoApplyThreshold: 0.95,
	taggerAutoApplyEnabled: true,
	taggerProvidersEnabled: {},
	taggerWeights: null,
	duplicateDurationEnabled: false,
	duplicateDurationToleranceSecs: 2,
	duplicateSimilarityThreshold: 85,
	searchEngines: [],
	shortcuts: defaultShortcutBindings(),
	loading: false,
	error: null,
}

// =============================================================================
// System Theme Detection
// =============================================================================

function getSystemTheme(): 'light' | 'dark' {
	if (typeof window === 'undefined') return 'dark'
	return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

// =============================================================================
// Store
// =============================================================================

/** Rust `HarmonyError` rejections surface as plain strings; mirror the collection-store unwrap. */
function errMsg(error: unknown, fallback: string): string {
	return typeof error === 'string' ? error : error instanceof Error ? error.message : fallback
}

// =============================================================================
// Shortcut binding format and shared helpers (T3 hook, T4 UI)
// =============================================================================

/**
 * A binding is a canonical `Modifiers+Key` string with modifiers ordered `Cmd`, `Alt`, `Shift`
 * (`Cmd` = Meta on macOS, Control elsewhere) and no whitespace: `M`, `Space`, `Cmd+Left`,
 * `Shift+Right`, `Cmd+Shift+N`, `Cmd+,`. Parse accepts common aliases (`ctrl`, `arrowleft`, `esc`)
 * and normalizes letter case; the canonical string is the identity for duplicate detection.
 */
export interface ParsedShortcutBinding {
	cmd: boolean
	alt: boolean
	shift: boolean
	key: string
}

/** Minimal KeyboardEvent shape consumed by `bindingFromKeyEvent` / `shortcutMatchesEvent`. */
export interface ShortcutKeyEvent {
	key: string
	code?: string
	ctrlKey?: boolean
	metaKey?: boolean
	altKey?: boolean
	shiftKey?: boolean
}

type ShortcutModifier = keyof Omit<ParsedShortcutBinding, 'key'>

function canonicalShortcutKey(token: string): string | null {
	const named = SHORTCUT_NAMED_KEYS[token.toLowerCase()]
	if (named) return named
	if (token.length === 1) {
		const ch = token
		if (/[a-z0-9]/i.test(ch)) return ch.toUpperCase()
		if (SHORTCUT_SINGLE_PUNCTUATION.includes(ch)) return ch
	}
	return null
}

/** Parses a binding string into canonical parts, or null when empty or malformed. */
export function parseShortcutBinding(raw: string): ParsedShortcutBinding | null {
	if (!raw || /\s/.test(raw)) return null
	const tokens = raw.split('+')
	if (tokens.some((t) => !t)) return null
	const key = canonicalShortcutKey(tokens[tokens.length - 1])
	if (!key) return null
	const parts: ParsedShortcutBinding = { cmd: false, alt: false, shift: false, key }
	for (const token of tokens.slice(0, -1)) {
		const modifier = SHORTCUT_MODIFIER_ALIASES[token.toLowerCase()] as ShortcutModifier | undefined
		if (!modifier || parts[modifier]) return null
		parts[modifier] = true
	}
	return parts
}

/** Formats canonical parts back into a binding string. */
export function formatShortcutBinding(parts: ParsedShortcutBinding): string {
	let prefix = ''
	if (parts.cmd) prefix += 'Cmd+'
	if (parts.alt) prefix += 'Alt+'
	if (parts.shift) prefix += 'Shift+'
	return prefix + parts.key
}

/** Physical `event.code` names whose canonical key is stable under macOS Option. */
const SHORTCUT_CODE_NAMED_KEYS: Record<string, string> = {
	Space: 'Space',
	ArrowLeft: 'Left',
	ArrowRight: 'Right',
	ArrowUp: 'Up',
	ArrowDown: 'Down',
	Escape: 'Escape',
	Enter: 'Enter',
	Backspace: 'Backspace',
	Delete: 'Delete',
	Tab: 'Tab',
	Home: 'Home',
	End: 'End',
	PageUp: 'PageUp',
	PageDown: 'PageDown',
	Comma: ',',
	Period: '.',
	Slash: '/',
	Semicolon: ';',
	Quote: "'",
	BracketLeft: '[',
	BracketRight: ']',
	Backslash: '\\',
	Minus: '-',
	Equal: '=',
	Backquote: '`',
}

function isMacKeyboard(): boolean {
	if (typeof navigator === 'undefined') return false
	const platform =
		(navigator as Navigator & { userAgentData?: { platform?: string } }).userAgentData?.platform ?? navigator.platform
	return /mac/i.test(platform ?? '')
}

/** On macOS, Option rewrites `event.key` to symbols; use the physical `event.code` instead. */
function keyFromMacAltEvent(event: ShortcutKeyEvent): string | null {
	const code = event.code
	if (!code) return null
	const letter = /^Key([A-Z])$/.exec(code)
	if (letter) return letter[1]
	const digit = /^Digit([0-9])$/.exec(code)
	if (digit) return digit[1]
	return SHORTCUT_CODE_NAMED_KEYS[code] ?? null
}

/** Formats a captured KeyboardEvent-like object into a canonical binding; null for bare modifiers. */
export function bindingFromKeyEvent(event: ShortcutKeyEvent): string | null {
	const macAltKey = event.altKey && isMacKeyboard() ? keyFromMacAltEvent(event) : null
	if (!macAltKey && SHORTCUT_BARE_MODIFIER_KEYS.includes(event.key)) return null
	const key =
		macAltKey ??
		(event.code === 'Space' || event.key === ' '
			? 'Space'
			: event.key === '+'
				? 'Plus'
				: canonicalShortcutKey(event.key))
	if (!key) return null
	return formatShortcutBinding({
		cmd: Boolean(event.metaKey || event.ctrlKey),
		alt: Boolean(event.altKey),
		shift: Boolean(event.shiftKey),
		key,
	})
}

/** True when the event matches the exact key and modifier combination of `binding`. */
export function shortcutMatchesEvent(binding: string, event: ShortcutKeyEvent): boolean {
	const parsed = parseShortcutBinding(binding)
	if (!parsed) return false
	return bindingFromKeyEvent(event) === formatShortcutBinding(parsed)
}

/**
 * Human-readable reason why a list cannot be saved, or null when it is complete (one entry
 * per default action), has unique actions and canonical, unique key combinations.
 * Mirrors `validate_shortcuts` in `harmony-domain/src/settings.rs`.
 */
export function validateShortcutBindings(bindings: ShortcutBinding[]): string | null {
	const defaults = defaultShortcutBindings()
	if (bindings.length === 0) return 'shortcuts must contain a binding for every action'
	const actions = new Set<string>()
	const seen = new Set<string>()
	for (const { action, binding } of bindings) {
		if (actions.has(action)) return `duplicate shortcut action '${action}'`
		actions.add(action)
		if (!defaults.some((entry) => entry.action === action)) return `unknown shortcut action '${action}'`
		const parsed = parseShortcutBinding(binding)
		if (!parsed) return `Invalid shortcut binding '${binding}' for action '${action}'`
		const combination = formatShortcutBinding(parsed)
		if (seen.has(combination)) return `Duplicate shortcut binding '${combination}' for action '${action}'`
		seen.add(combination)
	}
	if (actions.size !== defaults.length) {
		const missing = defaults.filter((entry) => !actions.has(entry.action)).map((entry) => entry.action)
		return `shortcuts are missing bindings for actions: ${missing.join(', ')}`
	}
	return null
}

/** Consumes the Rust-owned defaults generated into `shared/types/generated/shortcuts.ts`. */
export function defaultShortcutBindings(): ShortcutBinding[] {
	return DEFAULT_SHORTCUT_BINDINGS.map(({ action, binding }) => ({ action, binding }))
}

function createSettingsStore() {
	const { subscribe, set, update } = writable<SettingsState>(initialState)
	let systemThemeMediaQuery: MediaQueryList | null = null
	let mediaQueryHandler: ((e: MediaQueryListEvent) => void) | null = null

	function resolveTheme(theme: Theme): 'light' | 'dark' {
		if (theme === 'system') {
			return getSystemTheme()
		}
		return theme
	}

	function applyTheme(resolvedTheme: 'light' | 'dark') {
		if (typeof document === 'undefined') return
		const root = document.documentElement
		root.setAttribute('data-theme', resolvedTheme)
		// The boot script (app.html) writes inline --surface-0/--text-primary/--text-tertiary for a
		// flash-free first paint. Those inline values outrank the stylesheet's [data-theme] rules, so a
		// runtime theme switch would leave them stale (mismatched surfaces, invisible text). Clear them
		// here so theme.css becomes authoritative — by now it's loaded and supplies identical values, so
		// the removal is invisible on first load but lets every later switch re-theme correctly.
		root.style.removeProperty('--surface-0')
		root.style.removeProperty('--text-primary')
		root.style.removeProperty('--text-tertiary')
	}

	function applyAccentColor(color: AccentColor) {
		if (typeof document === 'undefined') return
		document.documentElement.setAttribute('data-accent', color)
	}

	function applyFont(font: Font) {
		if (typeof document === 'undefined') return
		document.documentElement.setAttribute('data-font', font)
	}

	function persistToLocalStorage(theme: Theme, accentColor: AccentColor, language?: Language, font?: Font) {
		if (typeof localStorage === 'undefined') return
		try {
			localStorage.setItem('harmony-theme', theme)
			localStorage.setItem('harmony-accent', accentColor)
			if (language) {
				localStorage.setItem('harmony-language', language)
			}
			if (font) {
				localStorage.setItem('harmony-font', font)
			}
		} catch {
			// localStorage not available or quota exceeded, ignore
		}
	}

	function setupSystemThemeListener() {
		if (typeof window === 'undefined') return

		// Clean up existing listener
		if (systemThemeMediaQuery && mediaQueryHandler) {
			systemThemeMediaQuery.removeEventListener('change', mediaQueryHandler)
		}

		systemThemeMediaQuery = window.matchMedia('(prefers-color-scheme: dark)')

		mediaQueryHandler = () => {
			const state = get({ subscribe })
			if (state.theme === 'system') {
				const resolved = getSystemTheme()
				update((s) => ({ ...s, resolvedTheme: resolved }))
				applyTheme(resolved)
			}
		}

		systemThemeMediaQuery.addEventListener('change', mediaQueryHandler)
	}

	function getAppName(): string {
		return 'Harmony'
	}

	function getMenuTranslations(): MenuTranslations {
		const t = get(translate)
		const appName = getAppName()
		return {
			// Menu titles
			file: t('menu.file'),
			edit: t('menu.edit'),
			playback: t('menu.playback'),
			view: t('menu.view'),
			window: t('menu.window'),
			help: t('menu.help'),
			// App menu items (about and quit contain app name via template)
			about: t('menu.about', { values: { appName } }),
			settings: t('menu.settings'),
			quit: t('menu.quit', { values: { appName } }),
			// File menu items
			importTracks: t('menu.importTracks'),
			newPlaylist: t('menu.newPlaylist'),
			newFolder: t('menu.newFolder'),
			quickExport: t('menu.quickExport'),
			// Edit menu items
			undo: t('menu.undo'),
			redo: t('menu.redo'),
			cut: t('menu.cut'),
			copy: t('menu.copy'),
			paste: t('menu.paste'),
			selectAll: t('menu.selectAll'),
			// Playback menu items
			playPause: t('menu.playPause'),
			stop: t('menu.stop'),
			nextTrack: t('menu.nextTrack'),
			previousTrack: t('menu.previousTrack'),
			seekForward: t('menu.seekForward'),
			seekBackward: t('menu.seekBackward'),
			fineSeekForward: t('menu.fineSeekForward'),
			fineSeekBackward: t('menu.fineSeekBackward'),
			volumeUp: t('menu.volumeUp'),
			volumeDown: t('menu.volumeDown'),
			mute: t('menu.mute'),
			jumpToPlaying: t('menu.jumpToPlaying'),
			// View menu items
			toggleEditor: t('menu.toggleEditor'),
			toggleQueue: t('menu.toggleQueue'),
			zoomIn: t('menu.zoomIn'),
			zoomOut: t('menu.zoomOut'),
			actualSize: t('menu.actualSize'),
			showDevTools: t('menu.showDevTools'),
			enterFullScreen: t('menu.enterFullScreen'),
			exitFullScreen: t('menu.exitFullScreen'),
			// Settings submenu
			settingsSubmenu: t('menu.settingsSubmenu'),
			settingsGeneral: t('menu.settingsGeneral'),
			settingsLibrary: t('menu.settingsLibrary'),
			settingsAppearance: t('menu.settingsAppearance'),
			settingsSound: t('menu.settingsSound'),
			settingsDiagnostics: t('menu.settingsDiagnostics'),
			// Window menu items
			minimize: t('menu.minimize'),
			zoom: t('menu.zoom'),
			// Help menu items
			featureTour: t('menu.featureTour'),
			reportIssue: t('menu.reportIssue'),
		}
	}

	async function updateMenuTranslations() {
		try {
			await rebuildMenu(getMenuTranslations())
		} catch (error) {
			console.error('Failed to rebuild menu:', error)
		}
	}

	return {
		subscribe,

		/**
		 * Load settings from backend
		 */
		async load(opts?: { skipLanguage?: boolean }) {
			update((s) => ({ ...s, loading: true, error: null }))

			try {
				const [settings, audioDevices] = await Promise.all([
					settingsApi.getSettings(),
					// get_audio_devices is desktop-only (#[cfg(feature = "desktop")]); on mobile the command
					// is absent, so default to an empty list rather than letting the whole load() reject and
					// fall back to hardcoded theme defaults.
					settingsApi.getAudioDevices().catch(() => [] as AudioDevice[]),
				])
				const resolvedTheme = resolveTheme(settings.theme)
				const loadedShortcuts = settings.shortcuts ?? defaultShortcutBindings()

				update((s) => ({
					...s,
					theme: settings.theme,
					accentColor: settings.accentColor,
					font: settings.font,
					audioDevice: settings.audioDevice,
					audioDevices,
					language: settings.language,
					keyNotationFormat: settings.keyNotationFormat,
					libraryOrganization: settings.libraryOrganization ?? 'date',
					dateFormat: settings.dateFormat ?? 'locale',
					exportFormat: settings.exportFormat ?? 'pdb',
					autoAnalyzeOnImport: settings.autoAnalyzeOnImport,
					autoSyncOnConnect: settings.autoSyncOnConnect,
					autoSyncOnChange: settings.autoSyncOnChange,
					continuousPlayback: settings.continuousPlayback,
					autoFetchMetadata: settings.autoFetchMetadata,
					transferTagsOnImport: settings.transferTagsOnImport,
					removeReleaseAfterImport: settings.removeReleaseAfterImport,
					followCheckCadence: settings.followCheckCadence ?? 'daily',
					collectionRefreshCadence: settings.collectionRefreshCadence ?? 'daily',
					autoFollowOnImport: settings.autoFollowOnImport ?? 'off',
					releaseDayReminders: settings.releaseDayReminders ?? true,
					newReleasesSummary: settings.newReleasesSummary ?? true,
					ignoredDeviceIds: settings.ignoredDeviceIds,
					tracklistColumns: normalizeTracklistColumns(settings.tracklistColumns),
					lastBackupAt: settings.lastBackupAt ?? null,
					backupFrequency: settings.backupFrequency ?? 'monthly',
					lastBackupType: settings.lastBackupType ?? null,
					hasCompletedOnboarding: settings.hasCompletedOnboarding,
					hasCompletedWizard: settings.hasCompletedWizard,
					uiZoom: settings.uiZoom ?? 1,
					taggerAutoApplyThreshold: settings.taggerAutoApplyThreshold ?? 0.95,
					taggerAutoApplyEnabled: settings.taggerAutoApplyEnabled ?? true,
					taggerProvidersEnabled: settings.taggerProvidersEnabled ?? {},
					taggerWeights: settings.taggerWeights ?? null,
					duplicateDurationEnabled: settings.duplicateDurationEnabled ?? false,
					duplicateDurationToleranceSecs: settings.duplicateDurationToleranceSecs ?? 2,
					duplicateSimilarityThreshold: settings.duplicateSimilarityThreshold ?? 85,
					searchEngines: settings.searchEngines ?? [],
					shortcuts: loadedShortcuts,
					resolvedTheme,
					loading: false,
				}))

				applyTheme(resolvedTheme)
				applyAccentColor(settings.accentColor)
				applyFont(settings.font)
				persistToLocalStorage(settings.theme, settings.accentColor, settings.language, settings.font)
				setupSystemThemeListener()

				if (!opts?.skipLanguage) {
					await setI18nLanguage(settings.language)
					await tick()
					await updateMenuTranslations()
				}
			} catch (error) {
				update((s) => ({
					...s,
					loading: false,
					error: error instanceof Error ? error.message : 'Failed to load settings',
				}))

				// Apply defaults on error
				const resolvedTheme = resolveTheme('system')
				applyTheme(resolvedTheme)
				applyAccentColor('blue')
				applyFont('ibm-plex-mono')
				setupSystemThemeListener()
			}
		},

		/**
		 * Set theme preference
		 */
		async setTheme(theme: Theme) {
			const resolvedTheme = resolveTheme(theme)
			const state = get({ subscribe })

			update((s) => ({ ...s, theme, resolvedTheme }))
			applyTheme(resolvedTheme)
			persistToLocalStorage(theme, state.accentColor)

			try {
				await settingsApi.setSetting('theme', theme)
			} catch (error) {
				console.error('Failed to save theme setting:', error)
			}
		},

		/**
		 * Set accent color
		 */
		async setAccentColor(color: AccentColor) {
			const state = get({ subscribe })

			update((s) => ({ ...s, accentColor: color }))
			applyAccentColor(color)
			persistToLocalStorage(state.theme, color)

			try {
				await settingsApi.setSetting('accent_color', color)
			} catch (error) {
				console.error('Failed to save accent color setting:', error)
			}
		},

		/**
		 * Set font family
		 */
		async setFont(font: Font) {
			const state = get({ subscribe })

			update((s) => ({ ...s, font }))
			applyFont(font)
			persistToLocalStorage(state.theme, state.accentColor, undefined, font)

			try {
				await settingsApi.setSetting('font', font)
			} catch (error) {
				console.error('Failed to save font setting:', error)
			}
		},

		/**
		 * Set audio output device
		 */
		async setAudioDevice(deviceName: string | null) {
			update((s) => ({ ...s, audioDevice: deviceName }))

			try {
				await settingsApi.setAudioDevice(deviceName)
			} catch (error) {
				console.error('Failed to save audio device setting:', error)
			}
		},

		/**
		 * Set display language
		 */
		async setLanguage(language: Language) {
			const state = get({ subscribe })

			update((s) => ({ ...s, language }))
			await setI18nLanguage(language)
			await tick()
			await updateMenuTranslations()
			persistToLocalStorage(state.theme, state.accentColor, language)

			try {
				await settingsApi.setSetting('language', language)
			} catch (error) {
				console.error('Failed to save language setting:', error)
			}
		},

		/**
		 * Set key notation format (standard or camelot)
		 */
		async setKeyNotationFormat(format: KeyNotationFormat) {
			update((s) => ({ ...s, keyNotationFormat: format }))

			try {
				await settingsApi.setSetting('key_notation_format', format)
			} catch (error) {
				console.error('Failed to save key notation format setting:', error)
			}
		},

		/**
		 * Set how newly imported music is stored in the collection folder
		 */
		async setLibraryOrganization(value: LibraryOrganization) {
			update((s) => ({ ...s, libraryOrganization: value }))

			try {
				await settingsApi.setSetting('library_organization', value)
			} catch (error) {
				console.error('Failed to save library organization setting:', error)
			}
		},

		/**
		 * Re-read the effective organization strategy after a scan may have detected
		 * and persisted it. Deliberately lighter than `load()`: no theme, language or
		 * menu side effects, and a failed read keeps the last known value.
		 */
		async refreshLibraryOrganization() {
			try {
				const settings = await settingsApi.getSettings()
				const value = settings?.libraryOrganization ?? 'date'
				update((s) => (s.libraryOrganization === value ? s : { ...s, libraryOrganization: value }))
			} catch (error) {
				console.error('Failed to refresh library organization:', error)
			}
		},

		/**
		 * Set date format
		 */
		async setDateFormat(format: DateFormat) {
			update((s) => ({ ...s, dateFormat: format }))

			try {
				await settingsApi.setSetting('date_format', format)
			} catch (error) {
				console.error('Failed to save date format setting:', error)
			}
		},

		/**
		 * Set export format (pdb or device_library_plus)
		 */
		async setExportFormat(format: ExportFormat) {
			update((s) => ({ ...s, exportFormat: format }))

			try {
				await settingsApi.setSetting('export_format', format)
			} catch (error) {
				console.error('Failed to save export format setting:', error)
			}
		},

		/**
		 * Set backup frequency
		 */
		async setBackupFrequency(frequency: BackupFrequency) {
			update((s) => ({ ...s, backupFrequency: frequency }))

			try {
				await settingsApi.setSetting('backup_frequency', frequency)
			} catch (error) {
				console.error('Failed to save backup frequency setting:', error)
			}
		},

		// Page zoom is backend-owned (desktop only): Rust snaps, applies, persists, and
		// answers with the applied level, so these never apply anything themselves.
		async setUiZoom(level: number) {
			try {
				const applied = await settingsApi.setUiZoom(level)
				update((s) => ({ ...s, uiZoom: applied }))
			} catch (error) {
				console.error('Failed to set UI zoom:', error)
			}
		},

		async zoomIn() {
			try {
				const applied = await settingsApi.stepUiZoom(1)
				update((s) => ({ ...s, uiZoom: applied }))
			} catch (error) {
				console.error('Failed to zoom in:', error)
			}
		},

		async zoomOut() {
			try {
				const applied = await settingsApi.stepUiZoom(-1)
				update((s) => ({ ...s, uiZoom: applied }))
			} catch (error) {
				console.error('Failed to zoom out:', error)
			}
		},

		async resetUiZoom() {
			try {
				const applied = await settingsApi.setUiZoom(1)
				update((s) => ({ ...s, uiZoom: applied }))
			} catch (error) {
				console.error('Failed to reset UI zoom:', error)
			}
		},

		/**
		 * Mirror a zoom change the backend applied on its own (native menu shortcuts)
		 */
		syncUiZoom(level: number) {
			update((s) => (s.uiZoom === level ? s : { ...s, uiZoom: level }))
		},

		/**
		 * Set auto-analyze on import
		 */
		async setAutoAnalyzeOnImport(enabled: boolean) {
			update((s) => ({ ...s, autoAnalyzeOnImport: enabled }))

			try {
				await settingsApi.setSetting('auto_analyze_on_import', enabled ? 'true' : 'false')
			} catch (error) {
				console.error('Failed to save auto analyze on import setting:', error)
			}
		},

		/**
		 * Set auto-sync on device connected
		 */
		async setAutoSyncOnConnect(enabled: boolean) {
			update((s) => ({ ...s, autoSyncOnConnect: enabled }))

			try {
				await settingsApi.setSetting('auto_sync_on_connect', enabled ? 'true' : 'false')
			} catch (error) {
				console.error('Failed to save auto sync on connect setting:', error)
			}
		},

		/**
		 * Set auto-sync on library changes
		 */
		async setAutoSyncOnChange(enabled: boolean) {
			update((s) => ({ ...s, autoSyncOnChange: enabled }))

			try {
				await settingsApi.setSetting('auto_sync_on_change', enabled ? 'true' : 'false')
			} catch (error) {
				console.error('Failed to save auto sync on change setting:', error)
			}
		},

		/**
		 * Set continuous playback
		 */
		async setContinuousPlayback(enabled: boolean) {
			update((s) => ({ ...s, continuousPlayback: enabled }))
			try {
				await settingsApi.setSetting('continuous_playback', enabled ? 'true' : 'false')
			} catch (error) {
				console.error('Failed to save continuous playback setting:', error)
			}
		},

		async setAutoFetchMetadata(enabled: boolean) {
			update((s) => ({ ...s, autoFetchMetadata: enabled }))
			try {
				await settingsApi.setSetting('auto_fetch_metadata', enabled ? 'true' : 'false')
			} catch (error) {
				console.error('Failed to save auto fetch metadata setting:', error)
			}
		},

		async setTransferTagsOnImport(enabled: boolean) {
			update((s) => ({ ...s, transferTagsOnImport: enabled }))
			try {
				await settingsApi.setSetting('transfer_tags_on_import', enabled ? 'true' : 'false')
			} catch (error) {
				console.error('Failed to save transfer tags on import setting:', error)
			}
		},

		async setRemoveReleaseAfterImport(enabled: boolean) {
			update((s) => ({ ...s, removeReleaseAfterImport: enabled }))
			try {
				await settingsApi.setSetting('remove_release_after_import', enabled ? 'true' : 'false')
			} catch (error) {
				console.error('Failed to save remove release after import setting:', error)
			}
		},

		async setFollowCheckCadence(cadence: FollowCheckCadence) {
			update((s) => ({ ...s, followCheckCadence: cadence }))
			try {
				await settingsApi.setSetting('follow_check_cadence', cadence)
			} catch (error) {
				console.error('Failed to save follow check cadence setting:', error)
			}
		},

		async setCollectionRefreshCadence(cadence: FollowCheckCadence) {
			update((s) => ({ ...s, collectionRefreshCadence: cadence }))
			try {
				await settingsApi.setSetting('collection_refresh_cadence', cadence)
			} catch (error) {
				console.error('Failed to save collection refresh cadence setting:', error)
			}
		},

		async setAutoFollowOnImport(value: AutoFollowOnImport) {
			update((s) => ({ ...s, autoFollowOnImport: value }))
			try {
				await settingsApi.setSetting('auto_follow_on_import', value)
			} catch (error) {
				console.error('Failed to save auto-follow on import setting:', error)
			}
		},

		async setReleaseDayReminders(enabled: boolean) {
			update((s) => ({ ...s, releaseDayReminders: enabled }))
			try {
				await settingsApi.setSetting('release_day_reminders', enabled ? 'true' : 'false')
			} catch (error) {
				console.error('Failed to save release-day reminders setting:', error)
			}
		},

		async setNewReleasesSummary(enabled: boolean) {
			update((s) => ({ ...s, newReleasesSummary: enabled }))
			try {
				await settingsApi.setSetting('new_releases_summary', enabled ? 'true' : 'false')
			} catch (error) {
				console.error('Failed to save new-releases summary setting:', error)
			}
		},

		/**
		 * Add a device to the ignore list
		 */
		async ignoreDevice(deviceId: string) {
			const state = get({ subscribe })
			if (state.ignoredDeviceIds.includes(deviceId)) return

			const newList = [...state.ignoredDeviceIds, deviceId]
			update((s) => ({ ...s, ignoredDeviceIds: newList }))

			try {
				await settingsApi.setSetting('ignored_device_ids', JSON.stringify(newList))
			} catch (error) {
				console.error('Failed to save ignored devices setting:', error)
			}
		},

		/**
		 * Remove a device from the ignore list
		 */
		async unignoreDevice(deviceId: string) {
			const state = get({ subscribe })
			const newList = state.ignoredDeviceIds.filter((id) => id !== deviceId)
			update((s) => ({ ...s, ignoredDeviceIds: newList }))

			try {
				await settingsApi.setSetting('ignored_device_ids', JSON.stringify(newList))
			} catch (error) {
				console.error('Failed to save ignored devices setting:', error)
			}
		},

		async setTracklistColumns(columns: TracklistColumnPref[]) {
			update((s) => ({ ...s, tracklistColumns: columns }))
			try {
				await settingsApi.setSetting('tracklist_columns', JSON.stringify(columns))
			} catch (error) {
				console.error('Failed to save tracklist columns setting:', error)
			}
		},

		/** Persist the context-menu search engine list (S7); rolls back and notifies on failure. */
		async setSearchEngines(engines: SearchEngineConfig[]): Promise<boolean> {
			const previous = get({ subscribe }).searchEngines
			update((s) => ({ ...s, searchEngines: engines }))
			try {
				await settingsApi.setSetting('search_engines', JSON.stringify(engines))
				return true
			} catch (error) {
				update((s) => ({ ...s, searchEngines: previous }))
				toastStore.error(errMsg(error, get(translate)('settings.general.searchEngines.saveFailed')))
				return false
			}
		},

		/** Persist configurable shortcut bindings (S2, S4) before exposing them; notifies on failure. */
		async setShortcuts(bindings: ShortcutBinding[]): Promise<boolean> {
			const validationError = validateShortcutBindings(bindings)
			if (validationError) {
				toastStore.error(validationError)
				return false
			}
			try {
				await settingsApi.setSetting('shortcuts', JSON.stringify(bindings))
				update((s) => ({ ...s, shortcuts: bindings }))
				return true
			} catch (error) {
				toastStore.error(errMsg(error, 'Failed to save shortcut bindings'))
				return false
			}
		},

		/**
		 * Refresh the list of available audio devices
		 */
		async refreshAudioDevices() {
			try {
				const audioDevices = await settingsApi.getAudioDevices()
				update((s) => ({ ...s, audioDevices }))
			} catch (error) {
				console.error('Failed to refresh audio devices:', error)
			}
		},

		async completeOnboarding() {
			update((s) => ({ ...s, hasCompletedOnboarding: true }))
			try {
				await settingsApi.setSetting('has_completed_onboarding', 'true')
			} catch (error) {
				console.error('Failed to save onboarding completion:', error)
			}
		},

		async completeWizard() {
			update((s) => ({ ...s, hasCompletedWizard: true }))
			try {
				await settingsApi.setSetting('has_completed_wizard', 'true')
			} catch (error) {
				console.error('Failed to save wizard completion:', error)
			}
		},

		async resetWizard() {
			update((s) => ({ ...s, hasCompletedWizard: false }))
			try {
				await settingsApi.setSetting('has_completed_wizard', 'false')
			} catch (error) {
				console.error('Failed to reset wizard:', error)
			}
		},

		/**
		 * Set tagger auto-apply enabled
		 */
		async setTaggerAutoApplyEnabled(enabled: boolean) {
			update((s) => ({ ...s, taggerAutoApplyEnabled: enabled }))
			try {
				await settingsApi.setSetting('tagger_auto_apply_enabled', enabled ? 'true' : 'false')
			} catch (error) {
				console.error('Failed to save tagger auto-apply enabled setting:', error)
			}
		},

		/**
		 * Enable or disable one tagger provider. The map is device-local and
		 * absence-tolerant: a missing entry means the provider is enabled, so the
		 * persisted JSON only needs the user's explicit choices.
		 */
		async setTaggerProvidersEnabled(provider: string, enabled: boolean) {
			const previous = get({ subscribe }).taggerProvidersEnabled
			const updated = { ...previous, [provider]: enabled }
			update((s) => ({ ...s, taggerProvidersEnabled: updated }))

			try {
				await settingsApi.setSetting('tagger_providers_enabled', JSON.stringify(updated))
			} catch (error) {
				update((s) => ({ ...s, taggerProvidersEnabled: previous }))
				toastStore.error(errMsg(error, get(translate)('settings.tagger.providersSaveFailed')))
			}
		},

		/**
		 * Set tagger auto-apply threshold (0.0 - 1.0)
		 */
		async setTaggerAutoApplyThreshold(threshold: number) {
			const clamped = Math.max(0, Math.min(1, threshold))
			update((s) => ({ ...s, taggerAutoApplyThreshold: clamped }))
			try {
				await settingsApi.setSetting('tagger_auto_apply_threshold', String(clamped))
			} catch (error) {
				console.error('Failed to save tagger auto-apply threshold setting:', error)
			}
		},

		/**
		 * Set tagger scoring weights (JSON string)
		 */
		async setTaggerWeights(weights: string | null) {
			update((s) => ({ ...s, taggerWeights: weights }))
			try {
				await settingsApi.setSetting('tagger_weights', weights ?? '')
			} catch (error) {
				console.error('Failed to save tagger weights setting:', error)
			}
		},

		/**
		 * Set whether duration filters duplicates (S3). A rejected write restores the
		 * previous value so the UI never shows an unsaved setting.
		 */
		async setDuplicateDurationEnabled(enabled: boolean) {
			const previous = get({ subscribe }).duplicateDurationEnabled
			update((s) => ({ ...s, duplicateDurationEnabled: enabled }))
			try {
				await settingsApi.setDuplicateDurationEnabled(enabled)
			} catch (error) {
				update((s) => ({ ...s, duplicateDurationEnabled: previous }))
				toastStore.error(errMsg(error, get(translate)('settings.duplicateFinder.saveFailed')))
			}
		},

		/**
		 * Set the duration tolerance in seconds (S4). No clamping: the backend rejects
		 * values outside 1-10 with an explicit error.
		 */
		async setDuplicateDurationTolerance(seconds: number) {
			const previous = get({ subscribe }).duplicateDurationToleranceSecs
			update((s) => ({ ...s, duplicateDurationToleranceSecs: seconds }))
			try {
				await settingsApi.setDuplicateDurationTolerance(seconds)
			} catch (error) {
				update((s) => ({ ...s, duplicateDurationToleranceSecs: previous }))
				toastStore.error(errMsg(error, get(translate)('settings.duplicateFinder.saveFailed')))
			}
		},

		/**
		 * Set the title/artist similarity threshold in percent (S5, 50-100).
		 */
		async setDuplicateSimilarityThreshold(percent: number) {
			const previous = get({ subscribe }).duplicateSimilarityThreshold
			update((s) => ({ ...s, duplicateSimilarityThreshold: percent }))
			try {
				await settingsApi.setDuplicateSimilarityThreshold(percent)
			} catch (error) {
				update((s) => ({ ...s, duplicateSimilarityThreshold: previous }))
				toastStore.error(errMsg(error, get(translate)('settings.duplicateFinder.saveFailed')))
			}
		},

		/**
		 * Reset store to initial state
		 */
		reset() {
			set(initialState)
		},
	}
}

export const settingsStore = createSettingsStore()

// =============================================================================
// Derived Stores
// =============================================================================

export const theme = derived(settingsStore, ($s) => $s.theme)

export const accentColor = derived(settingsStore, ($s) => $s.accentColor)

export const font = derived(settingsStore, ($s) => $s.font)

export const uiZoom = derived(settingsStore, ($s) => $s.uiZoom)

export const resolvedTheme = derived(settingsStore, ($s) => $s.resolvedTheme)

export const audioDevice = derived(settingsStore, ($s) => $s.audioDevice)

export const audioDevices = derived(settingsStore, ($s) => $s.audioDevices)

export const language = derived(settingsStore, ($s) => $s.language)

export const keyNotationFormat = derived(settingsStore, ($s) => $s.keyNotationFormat)

export const dateFormat = derived(settingsStore, ($s) => $s.dateFormat)

export const exportFormat = derived(settingsStore, ($s) => $s.exportFormat)

export const autoAnalyzeOnImport = derived(settingsStore, ($s) => $s.autoAnalyzeOnImport)

export const autoSyncOnConnect = derived(settingsStore, ($s) => $s.autoSyncOnConnect)

export const autoSyncOnChange = derived(settingsStore, ($s) => $s.autoSyncOnChange)

export const continuousPlayback = derived(settingsStore, ($s) => $s.continuousPlayback)

export const autoFetchMetadata = derived(settingsStore, ($s) => $s.autoFetchMetadata)

export const transferTagsOnImport = derived(settingsStore, ($s) => $s.transferTagsOnImport)

export const removeReleaseAfterImport = derived(settingsStore, ($s) => $s.removeReleaseAfterImport)

export const followCheckCadence = derived(settingsStore, ($s) => $s.followCheckCadence)
export const collectionRefreshCadence = derived(settingsStore, ($s) => $s.collectionRefreshCadence)

export const autoFollowOnImport = derived(settingsStore, ($s) => $s.autoFollowOnImport)

export const releaseDayReminders = derived(settingsStore, ($s) => $s.releaseDayReminders)

export const newReleasesSummary = derived(settingsStore, ($s) => $s.newReleasesSummary)

export const ignoredDeviceIds = derived(settingsStore, ($s) => $s.ignoredDeviceIds)

export const tracklistColumns = derived(settingsStore, ($s) => $s.tracklistColumns)

export const lastBackupAt = derived(settingsStore, ($s) => $s.lastBackupAt)

export const backupFrequency = derived(settingsStore, ($s) => $s.backupFrequency)

export const lastBackupType = derived(settingsStore, ($s) => $s.lastBackupType)

export const hasCompletedOnboarding = derived(settingsStore, ($s) => $s.hasCompletedOnboarding)

export const hasCompletedWizard = derived(settingsStore, ($s) => $s.hasCompletedWizard)

export const settingsLoading = derived(settingsStore, ($s) => $s.loading)

export const taggerAutoApplyThreshold = derived(settingsStore, ($s) => $s.taggerAutoApplyThreshold)

export const taggerAutoApplyEnabled = derived(settingsStore, ($s) => $s.taggerAutoApplyEnabled)

export const taggerProvidersEnabled = derived(settingsStore, ($s) => $s.taggerProvidersEnabled)

export const taggerWeights = derived(settingsStore, ($s) => $s.taggerWeights)

export const duplicateDurationEnabled = derived(settingsStore, ($s) => $s.duplicateDurationEnabled)

export const duplicateDurationToleranceSecs = derived(settingsStore, ($s) => $s.duplicateDurationToleranceSecs)

export const duplicateSimilarityThreshold = derived(settingsStore, ($s) => $s.duplicateSimilarityThreshold)

export const searchEngines = derived(settingsStore, ($s) => $s.searchEngines)

export const shortcuts = derived(settingsStore, ($s) => $s.shortcuts)

/** True while the Shortcuts tab is recording a key, so the global hook stays inert. */
export const shortcutCaptureActive = writable(false)
