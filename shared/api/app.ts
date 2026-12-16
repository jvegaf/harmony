import { invoke } from '@tauri-apps/api/core'

export interface AppInfo {
	version: string
	isDev: boolean
	dataDir: string
}

/**
 * Get application info including version and data directory
 */
export async function getAppInfo(): Promise<AppInfo> {
	return invoke<AppInfo>('get_app_info')
}

/**
 * Open the native share sheet for a URL (iOS UIActivityViewController / Android ACTION_SEND
 * chooser). Safe no-op on desktop, which keeps its own Open/Copy URL menu items instead.
 */
export async function shareUrl(url: string, title?: string): Promise<void> {
	return invoke('share_url', { url, title: title ?? null })
}

/**
 * Open browser developer tools (only available in dev mode)
 */
export async function openDevTools(): Promise<void> {
	return invoke('open_dev_tools')
}

/**
 * Close browser developer tools (only available in dev mode)
 */
export async function closeDevTools(): Promise<void> {
	return invoke('close_dev_tools')
}

/**
 * Set the enabled state of a native menu item by its ID
 */
export async function setMenuItemEnabled(id: string, enabled: boolean): Promise<void> {
	return invoke('set_menu_item_enabled', { id, enabled })
}

/**
 * Enable or disable all menu items whose keyboard accelerators conflict
 * with native file dialog navigation (arrows, Space, M, etc.)
 */
export async function setDialogConflictingItemsEnabled(enabled: boolean): Promise<void> {
	return invoke('set_dialog_conflicting_items_enabled', { enabled })
}

/**
 * Enable or disable all menu items that should be inaccessible
 * during the onboarding wizard.
 */
export async function setOnboardingItemsEnabled(enabled: boolean): Promise<void> {
	return invoke('set_onboarding_items_enabled', { enabled })
}

export interface MenuTranslations {
	// Menu titles
	file: string
	edit: string
	playback: string
	view: string
	window: string
	help: string
	// App menu items (about and quit use {appName} placeholder, formatted before sending)
	about: string
	settings: string
	quit: string
	// App menu items (macOS only: Hide, Hide Others, Show All)
	hide: string
	hideOthers: string
	showAll: string
	// File menu items
	importTracks: string
	newPlaylist: string
	newFolder: string
	quickExport: string
	// Edit menu items
	undo: string
	redo: string
	cut: string
	copy: string
	paste: string
	selectAll: string
	// Playback menu items
	playPause: string
	stop: string
	nextTrack: string
	previousTrack: string
	seekForward: string
	seekBackward: string
	fineSeekForward: string
	fineSeekBackward: string
	volumeUp: string
	volumeDown: string
	mute: string
	jumpToPlaying: string
	// View menu items
	toggleEditor: string
	toggleQueue: string
	zoomIn: string
	zoomOut: string
	actualSize: string
	showDevTools: string
	enterFullScreen: string
	exitFullScreen: string
	// Settings submenu
	settingsSubmenu: string
	settingsGeneral: string
	settingsLibrary: string
	settingsAppearance: string
	settingsSound: string
	settingsDiagnostics: string
	// Window menu items
	minimize: string
	zoom: string
	// Help menu items
	featureTour: string
	reportIssue: string
}

/**
 * Rebuild the application menu with translated labels
 */
export async function rebuildMenu(translations: MenuTranslations): Promise<void> {
	return invoke('rebuild_menu', { translations })
}
