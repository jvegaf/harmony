// Re-export all stores
export { appStore, appInfo, isDev, appVersion, appDataDir, appLoading, devToolsOpen } from './app'
export { libraryStore, sortedTracks, displayedTracks, trackCount, isLoading } from './library'
export {
	artworkProgress,
	startListening as startArtworkProgressListening,
	stopListening as stopArtworkProgressListening,
} from './artworkProgress'
export {
	startListening as startWaveformProgressListening,
	stopListening as stopWaveformProgressListening,
} from './waveformProgress'
export {
	scanProgress,
	startListening as startScanProgressListening,
	stopListening as stopScanProgressListening,
	dismiss as dismissScanProgress,
} from './scanProgress'
export {
	playerStore,
	isPlaying,
	currentTrack,
	playbackPosition,
	playbackDuration,
	volume,
	playbackProgress,
	shuffleEnabled,
	repeatMode,
	playbackSource,
	playbackSpeed,
	previewInfo,
	previewTrackIndex,
} from '$shared/stores/player'
export { tagsStore, allTags, getTagById, getCategoryById, computeTagStates } from '$shared/stores/tags'
export { taggerStore } from '$shared/stores/tagger'
export {
	playlistsStore,
	rootPlaylists,
	getPlaylistChildren,
	buildPlaylistTree,
	collectDescendantIds,
} from '$shared/stores/playlists'
export type { PlaylistTreeNode } from '$shared/stores/playlists'
export {
	uiStore,
	activeView,
	selectedTrackIds,
	selectedTrackCount,
	hasSelection,
	recentlyToggledMixedTags,
	selectedTagIds,
	tagFilterMode,
	scrollOffset,
} from '$shared/stores/ui'
export {
	uiLayoutStore,
	rightSidebarVisible,
	rightSidebarWidth,
	queuePanelVisible,
	selectedTreeIds,
	contextMenuPlaylistId,
	playlistScrollOffsets,
} from './uiLayout'
export { toastStore, toasts, hasToasts } from '$shared/stores/toast'
export type { Toast, ToastType } from '$shared/stores/toast'
export {
	settingsStore,
	theme,
	accentColor,
	resolvedTheme,
	settingsLoading,
	keyNotationFormat,
	language,
	dateFormat,
	tracklistColumns,
	continuousPlayback,
	hasCompletedOnboarding,
	hasCompletedWizard,
	uiZoom,
} from '$shared/stores/settings'
export {
	devicesStore,
	devices,
	deviceCount,
	hasDevices,
	devicesLoading,
	visibleDevices,
	visibleDeviceCount,
	hasVisibleDevices,
} from './devices'
export { diagnosticsStore, diagnosticEntries, systemInfo, diagnosticsLoading, errorCount } from './diagnostics'
export { missingTracksStore, missingTrackIds, checkingTrackIds } from './missingTracks'
export {
	dragStore,
	isDragging,
	dragData,
	dragPosition,
	hoveredDropTarget,
	isDraggingTracks,
	isDraggingPlaylist,
	isDraggingTag,
	needsDropTargetRefresh,
} from './drag'
export type { DragData } from './drag'
export { crashStore, hasCrashed, crashError } from './crash'
export type { CrashInfo } from './crash'
export { analysisStore, analyzingTrackIds, isAnalyzing } from './analysis'
export {
	followStore,
	followedSources,
	followNewCount,
	followedEntityKeys,
	sortedFollowedSources,
} from '$shared/stores/follow'
export type { FollowSort } from '$shared/stores/follow'
export {
	collectionStore,
	collectionAccounts,
	collectionItems,
	hasLinkedCollection,
	fullyOwnedReleaseIds,
	partiallyOwnedReleaseIds,
	ownedReleaseIds,
	ownedTrackIds,
} from '$shared/stores/collection'
export { traktorStore } from './traktor'
export { updaterStore, updateStatus, updateAvailable } from './updater'
export { pageActions } from './pageActions'
export type { PageActions } from './pageActions'
export { locateStore, pendingScrollTrackId } from './locate'
