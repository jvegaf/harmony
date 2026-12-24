// Types mirrored from `harmony-domain` Rust DTOs. Regenerate with `pnpm gen:types`.
// Hand-written UI-only types follow below.
import type {
	AccentColor,
	AutoFollowOnImport,
	BackupFrequency,
	CueType,
	DateFormat,
	FollowCheckCadence,
	Font,
	KeyNotationFormat,
	Language,
	LibraryOrganization,
	Playlist,
	SearchEngineConfig,
	ShortcutBinding,
	Tag,
	TagCategory,
	Theme,
	Track,
} from './generated'

export type {
	AccentColor,
	AccountRefreshResult,
	AddToPlaylistResult,
	AudioDevice,
	AutoFollowOnImport,
	BackupCollectionAccount,
	BackupCollectionAccountState,
	BackupCollectionItem,
	BackupCounts,
	BackupData,
	BackupDiscoveryReleaseSource,
	BackupDiscoveryReleaseTag,
	BackupDiscoveryTrackTag,
	BackupFollowedSource,
	BackupFollowedSourceRelease,
	BackupFollowedSourceState,
	BackupFrequency,
	BackupInfo,
	BackupPlaylistDiscoveryRelease,
	BackupPlaylistDiscoveryTrack,
	BackupProgress,
	BackupStatus,
	BackupTrack,
	BackupTrackTag,
	BeatportArtist,
	BeatportGenre,
	BeatportNamedEntity,
	BeatportRecommendation,
	BeatportRelease,
	BulkImportProgress,
	BulkImportResult,
	CheckpointState,
	CollectionAccount,
	CollectionGapItem,
	CollectionItem,
	CollectionOwnership,
	CollectionRefreshSummary,
	Cue,
	CueType,
	DateFormat,
	DateOperator,
	DeviceExport,
	DeviceTrack,
	DiagnosticEntry,
	DiagnosticLevel,
	DiagnosticsReport,
	DiscoveryFilter,
	DiscoveryRelease,
	DiscoveryReleaseCreate,
	DiscoveryReleaseUpdate,
	DiscoveryTrack,
	DiscoveryTrackCreate,
	DuplicateGroup,
	DuplicateResolution,
	DuplicateScanParams,
	DuplicateScanResult,
	DuplicateTrack,
	DuplicateTrackRef,
	EmbeddedArtwork,
	EnumOperator,
	ExportCheckpoint,
	ExportProgress,
	ExportRequest,
	ExportResult,
	ExportStatus,
	FileMatchResult,
	FollowCheckCadence,
	FollowedReleasesFound,
	FollowedSource,
	FollowedSourceCreate,
	FollowHealth,
	FollowType,
	Font,
	ImportResult,
	ImportResultWithDuplicates,
	KeyNotationFormat,
	Language,
	LibraryOrganization,
	MatchMode,
	MoveConflict,
	MovePlaylistResult,
	NumericOperator,
	Playlist,
	PlaylistCoverArt,
	PlaylistTrack,
	PreviewStream,
	ProviderError,
	ProviderSearchResult,
	RankedSearchResult,
	ScannedPage,
	ScannedRelease,
	ScanPageProgress,
	ScoredTagCandidate,
	ScrapedCollectionItem,
	SearchEngineConfig,
	ShortcutBinding,
	SmartCondition,
	SmartLimit,
	SmartRules,
	SortDirection as SmartSortDirection,
	SourceCheckResult,
	SystemInfo,
	Tag,
	TagCandidate,
	TagCategory,
	TagOperator,
	TagSearchQuery,
	TextOperator,
	Theme,
	Track,
	TrackFilter,
	TrackMetadataPatch,
	TrackUpdate,
	UsbDevice,
} from './generated'

// =============================================================================
// Track Color Types
// =============================================================================

export type TrackColor = 'pink' | 'red' | 'orange' | 'yellow' | 'green' | 'aqua' | 'blue' | 'purple'

export const TRACK_COLORS: { id: TrackColor; label: string; hex: string }[] = [
	{ id: 'pink', label: 'Pink', hex: '#FF6B9D' },
	{ id: 'red', label: 'Red', hex: '#FF5252' },
	{ id: 'orange', label: 'Orange', hex: '#FF9500' },
	{ id: 'yellow', label: 'Yellow', hex: '#FFCC00' },
	{ id: 'green', label: 'Green', hex: '#50C878' },
	{ id: 'aqua', label: 'Aqua', hex: '#00CED1' },
	{ id: 'blue', label: 'Blue', hex: '#1E90FF' },
	{ id: 'purple', label: 'Purple', hex: '#9370DB' },
]

// ROYGBIV sort order (no-color at end with 999)
export const COLOR_SORT_ORDER: Record<TrackColor, number> = {
	red: 0,
	orange: 1,
	yellow: 2,
	green: 3,
	aqua: 4,
	blue: 5,
	purple: 6,
	pink: 7,
}

// =============================================================================
// Tag Category Color Types
// =============================================================================

export type TagCategoryColor =
	| 'red'
	| 'orange'
	| 'amber'
	| 'green'
	| 'teal'
	| 'blue'
	| 'indigo'
	| 'violet'
	| 'pink'
	| 'rose'

export const TAG_CATEGORY_COLORS: { id: TagCategoryColor; label: string; hex: string }[] = [
	{ id: 'red', label: 'Red', hex: '#ef4444' },
	{ id: 'orange', label: 'Orange', hex: '#f97316' },
	{ id: 'amber', label: 'Amber', hex: '#f59e0b' },
	{ id: 'green', label: 'Green', hex: '#22c55e' },
	{ id: 'teal', label: 'Teal', hex: '#14b8a6' },
	{ id: 'blue', label: 'Blue', hex: '#3b82f6' },
	{ id: 'indigo', label: 'Indigo', hex: '#6366f1' },
	{ id: 'violet', label: 'Violet', hex: '#8b5cf6' },
	{ id: 'pink', label: 'Pink', hex: '#ec4899' },
	{ id: 'rose', label: 'Rose', hex: '#f43f5e' },
]

/** Fallback chip/dot color when neither a tag nor its category has one (the indigo preset). */
export const DEFAULT_TAG_COLOR = '#6366f1'

export const ACCENT_TO_TAG_COLOR_HEX: Record<AccentColor, string> = {
	blue: '#3b82f6',
	indigo: '#6366f1',
	violet: '#8b5cf6',
	purple: '#8b5cf6',
	pink: '#ec4899',
	rose: '#f43f5e',
	orange: '#f97316',
	amber: '#f59e0b',
	emerald: '#22c55e',
	teal: '#14b8a6',
}

export function pickTagCategoryColor(existingCategories: TagCategory[], accentColor: AccentColor): string {
	if (existingCategories.length === 0) {
		return ACCENT_TO_TAG_COLOR_HEX[accentColor]
	}

	const usedColors = new Set(existingCategories.map((c) => c.color).filter(Boolean))
	const available = TAG_CATEGORY_COLORS.filter((c) => !usedColors.has(c.hex))

	const pool = available.length > 0 ? available : TAG_CATEGORY_COLORS
	return pool[Math.floor(Math.random() * pool.length)].hex
}

// =============================================================================
// Artwork Types
// =============================================================================

export type ArtworkSource = 'extracted' | 'user_provided' | 'pending'

// =============================================================================
// Track Types
// =============================================================================

/**
 * Outcome of a recursive scan of this device's configured music folder.
 *
 * `scanned_count` counts supported audio files discovered, not files walked.
 * `imported_track_ids` carries ids only: callers refresh the library instead of
 * prepending partial track objects.
 */
export interface LibraryFolderScanResult {
	scanned_count: number
	imported_count: number
	skipped_existing_count: number
	failed_count: number
	imported_track_ids: string[]
	errors: string[]
}

/**
 * Live progress emitted once per processed file while a music-folder scan runs.
 *
 * This is an event payload, not a return value: it is separate from
 * `LibraryFolderScanResult` and flows through the `library-scan-progress` event.
 */
export interface LibraryScanProgress {
	current: number
	total: number
	imported_count: number
	skipped_existing_count: number
	failed_count: number
	current_file: string | null
}

/**
 * Payload of the `library-import-progress` event emitted by both manual import
 * commands. Live ticks carry the running counts; the final tick (`finished`)
 * carries the complete imported / duplicates / errors outcome.
 */
export interface LibraryImportProgress {
	current: number
	total: number
	current_file: string | null
	imported_count: number
	duplicate_count: number
	failed_count: number
	finished: boolean
}

/**
 * Payload of the `library-artwork-started` event: the ids a background artwork pass
 * is about to process, so the UI can show a pending indicator on those rows.
 */
export interface LibraryArtworkStarted {
	track_ids: string[]
}

/**
 * Payload of the `library-artwork-ready` event: the deferred artwork worker
 * finished a track, so the frontend can patch its row without a refetch.
 */
export interface LibraryArtworkReady {
	track_id: string
	artwork_path: string
}

/** Trigger of a background peaks pass, matching the backend `PeaksTrigger` snake_case names. */
export type WaveformTrigger = 'import' | 'scan' | 'startup'

/**
 * Payload of the `library-waveform-started` event: the ids a background peaks pass
 * is about to process, so the UI can mark those rows as pending.
 */
export interface LibraryWaveformStarted {
	trigger: WaveformTrigger
	track_ids: string[]
}

/**
 * Payload of the `library-waveform-ready` event: one computed track's shallow peaks,
 * so the frontend can patch its row without a refetch.
 */
export interface LibraryWaveformReady {
	track_id: string
	waveform_data: number[]
}

/**
 * Payload of the `library-waveform-finished` event: the batch counts of one peaks pass.
 */
export interface LibraryWaveformFinished {
	trigger: WaveformTrigger
	requested: number
	computed: number
	skipped: number
	failed: number
}

// =============================================================================
// Duplicate Track Detection Types
// =============================================================================

export type DuplicateResolutionAction = 'skip' | 'update_path' | 'replace'

// =============================================================================
// Bulk Edit Types
// =============================================================================

export interface BulkEditValue<T> {
	value: T | null // The value if all tracks have the same value
	mixed: boolean // True if tracks have different values
	count: number // Number of tracks with non-null values
}

export interface BulkTrackInfo {
	title: BulkEditValue<string>
	artist: BulkEditValue<string>
	album: BulkEditValue<string>
	year: BulkEditValue<number>
	genre: BulkEditValue<string>
	label: BulkEditValue<string>
	bpm: BulkEditValue<number>
	key: BulkEditValue<string>
	rating: BulkEditValue<number>
	artworkPath: BulkEditValue<string>
	artworkSource: BulkEditValue<ArtworkSource>
}

// =============================================================================
// Tag Types
// =============================================================================

export type TagSelectionState = 'active' | 'inactive' | 'mixed'

export type TagFilterMode = 'and' | 'or'

// =============================================================================
// Playlist Types
// =============================================================================

export type MoveConflictResolution = 'overwrite' | 'merge'

// =============================================================================
// Smart Playlist Types
// =============================================================================

// =============================================================================
// Playback Types
// =============================================================================

export interface PlaybackState {
	is_playing: boolean
	position_ms: number
	duration_ms: number
	volume: number
	speed: number
	current_track_id: string | null
	current_track_path: string | null
}

/**
 * Payload of the `audio-output-device-lost` event: the output device library playback was
 * using disappeared. The backend has already rebuilt the stream on the new default and left
 * it paused, so `playbackState` is authoritative and always has `is_playing: false`.
 */
export interface AudioDeviceLostPayload {
	/** Device playback was on when it died; null if the name couldn't be read. */
	lostDevice: string | null
	/** Device the stream was rebuilt on; null when no output device exists at all. */
	newDevice: string | null
	/** False when playback was already paused — fix up state silently, don't toast. */
	wasPlaying: boolean
	playbackState: PlaybackState
}

// =============================================================================
// Cue Types
// =============================================================================

// =============================================================================
// UI Types
// =============================================================================

export type SortDirection = 'asc' | 'desc'

export type TrackSortField =
	| 'title'
	| 'artist'
	| 'album'
	| 'genre'
	| 'bpm'
	| 'key'
	| 'duration_ms'
	| 'date_added'
	| 'rating'
	| 'color'
	| 'label'
	| 'bitrate'
	| 'origin'
	| 'year'
	| 'provider'
	// Not a column: the natural order the backend already returns for a playlist's
	// members (junction positions, or smart-rule order). Selecting it disables sorting.
	| 'playlist_order'

export type TracklistColumnId =
	| 'color'
	| 'artwork'
	| 'title'
	| 'artist'
	| 'album'
	| 'genre'
	| 'label'
	| 'origin'
	| 'bpm'
	| 'key'
	| 'duration_ms'
	| 'waveform'
	| 'bitrate'
	| 'year'
	| 'date_added'
	| 'tags'
	| 'rating'
	| 'provider'

// Rust stores the column id as an unrestricted String; the UI relies on this closed set.
export interface TracklistColumnPref {
	id: TracklistColumnId
	visible: boolean
}

export interface SortConfig {
	field: TrackSortField
	direction: SortDirection
}

export interface ContextMenuItem {
	id: string
	label: string
	/** Native hover tooltip (title attribute) — a hint shown on the menu item. */
	tooltip?: string
	/** When true, running the action does not close the menu (multi-toggle pickers). */
	keepOpen?: boolean
	icon?: string
	iconFill?: boolean
	shortcut?: string
	disabled?: boolean
	divider?: boolean
	action?: () => void
	submenu?: ContextMenuItem[]
	colorDot?: string
	selected?: boolean
	variant?: 'default' | 'danger'
}

// =============================================================================
// Breadcrumb Types
// =============================================================================

export type BreadcrumbType = 'library' | 'folder' | 'playlist' | 'smart_playlist'

export interface BreadcrumbItem {
	id: string | null // null for Library root
	name: string
	type: BreadcrumbType
	playlist?: Playlist // Reference to playlist/folder for context menu
	count?: number // Track count or child count (last item only)
	countLabel?: string // "tracks" or "items"
}

// =============================================================================
// Sidebar View Types
// =============================================================================

export type ActiveView = 'library'

export type SidebarView = 'library' | 'playlist' | 'tag' | 'folder'

export interface SidebarState {
	view: SidebarView
	selectedPlaylistId: string | null
	selectedFolderId: string | null
	selectedTagId: string | null
}

// =============================================================================
// Device Types
// =============================================================================

// =============================================================================
// Settings Types
// =============================================================================

export type ExportFormat = 'pdb' | 'device_library_plus'

export type SettingsPage =
	| 'general'
	| 'appearance'
	| 'library'
	| 'sound'
	| 'diagnostics'
	| 'about'
	| 'tagger'
	| 'traktor'
	| 'duplicateFinder'
	| 'shortcuts'

// The Rust AppSettings DTO has no `exportFormat` (it is a frontend-only setting),
// so this one stays hand-written until the backend stores it.
export interface AppSettings {
	theme: Theme
	accentColor: AccentColor
	font: Font
	audioDevice: string | null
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
	/** Device-local, desktop-only webview page zoom (1 = 100%). */
	uiZoom: number
	/** Tagger scoring weights as JSON string. */
	taggerWeights: string | null
	/** Auto-apply threshold (0.0-1.0). Candidates above this are applied without confirmation. */
	taggerAutoApplyThreshold: number
	/** Whether auto-apply is enabled. */
	taggerAutoApplyEnabled: boolean
	/** Device-local per-provider tagger toggles; a missing entry means enabled. */
	taggerProvidersEnabled: Record<string, boolean>
	/** Whether duration is a hard filter when finding duplicates. */
	duplicateDurationEnabled: boolean
	/** Duration tolerance in seconds (1-10). */
	duplicateDurationToleranceSecs: number
	/** Minimum title/artist text similarity in percent (50-100). */
	duplicateSimilarityThreshold: number
	/** Device-local list of context-menu search engines (defaults plus user-added ones). */
	searchEngines: SearchEngineConfig[]
	/** Device-local configurable global shortcut bindings (defaults for every hook action). */
	shortcuts: ShortcutBinding[]
}

// =============================================================================
// Diagnostics Types
// =============================================================================

// =============================================================================
// Export Types
// =============================================================================

// =============================================================================
// Sync Types
// =============================================================================

export type SyncStatus = 'pending' | 'syncing' | 'generating_database' | 'completed' | 'failed'

export interface SyncProgress {
	status: SyncStatus
	deviceId: string
	deviceName: string
	currentFile: string | null
	filesSynced: number
	filesTotal: number
}

export interface SyncResult {
	success: boolean
	tracksSynced: number
	tracksSkipped: number
	playlistsSynced: string[]
	errors: string[]
}

export interface DeviceInfo {
	deviceId: string
	deviceName: string
}

// =============================================================================
// Analysis Types
// =============================================================================

export interface AnalysisResult {
	track_id: string
	bpm: number | null
	key: string | null
	success: boolean
	error: string | null
}

export type AnalysisStatus = 'pending' | 'analyzing' | 'completed' | 'failed' | 'cancelled'

export interface AnalysisProgress {
	status: AnalysisStatus
	current_track_id: string | null
	tracks_analyzed: number
	tracks_total: number
	result: AnalysisResult | null
	updated_track: Track | null
}

export interface TrackAnalysisEvent {
	track_id: string
	state: AnalysisStatus
	result: AnalysisResult | null
	updated_track: Track | null
	error: string | null
}

// =============================================================================
// Follow (artists & labels)
// =============================================================================

export type SourceType = 'bandcamp' | 'soundcloud' | 'youtube' | 'discogs' | 'other'

// =============================================================================
// Purchased collection (linked Bandcamp fan accounts + owned items)
// =============================================================================

// =============================================================================
// Playback queue (two-tier: implicit context queue + explicit user queue)
// =============================================================================

/**
 * The identity of one queued playable unit. Persisted shape (ids only) so the explicit
 * queue can survive a relaunch and be re-resolved by id.
 */
export type QueuePayload = { kind: 'library'; trackId: string }

/** One entry in the explicit user queue. `entryId` is a stable per-entry id (NOT track id —
 *  the same track can be queued twice) so reorder/remove can target a single occurrence. */
export interface QueueItem {
	entryId: string
	payload: QueuePayload
}

/**
 * A runtime "Up Next" row for the UI: the resolved pick plus where it came from. User entries carry
 * their queue `entryId` (for reorder/remove); context entries carry a synthetic key. Not persisted —
 * rebuilt from live state whenever the queue changes.
 */
export type UpNextEntry = {
	/** Queue `entryId` for user items; a synthetic `pickKey:n` key for context items. */
	key: string
	source: 'user' | 'context'
	kind: 'library'
	track: Track
}

// =============================================================================
// Backup Types
// =============================================================================

// =============================================================================
// Tagger Types
// =============================================================================

// =============================================================================
// Beatport Recommendations Types
// =============================================================================

// =============================================================================
// Traktor NML Import Types
// =============================================================================

/**
 * Kind of a node in the Traktor playlist forest. Mirrors `NmlNodeKind` in
 * `services/traktor/model.rs`; the wire representation is lowercase.
 */
export type TraktorNodeKind = 'folder' | 'playlist' | 'smartlist'

/**
 * A cue as it would be written to Harmony's `cues` table.
 *
 * Mirrors `MappedCue` in `services/traktor/mapper.rs` in snake_case. Optional
 * fields are `T | null` because serde emits `null` for `None`. Positions keep
 * Traktor's full float precision; the DB boundary rounds them once.
 */
export interface TraktorMappedCue {
	position_ms: number
	cue_type: CueType
	loop_end_ms: number | null
	/** 0-based slot (`0..=7`), the same base as Traktor's `HOTCUE`. */
	hot_cue_index: number | null
	name: string | null
}

/** A track as it would be imported. Mirrors `MappedTrack` in `mapper.rs`. */
export interface TraktorMappedTrack {
	file_path: string
	/** Whether `file_path` resolved to a host path on this machine. False means a Windows drive volume has no matching mount root here. */
	location_resolved: boolean
	title: string | null
	artist: string | null
	album: string | null
	/** Traktor's `TEMPO BPM`. Reported, never written to `tracks.bpm` (decision D10). */
	bpm: number | null
	/** Canonical Camelot, e.g. `"6B"`. Never the raw `INFO KEY`. */
	key: string | null
	grid_bpm: number | null
	/** Full float milliseconds as Traktor wrote it; rounded once at the DB boundary. */
	grid_position_ms: number | null
	/** `INFO RANKING` (0-255) mapped onto Harmony's 0-5 stars (decision D7). */
	rating: number | null
	/** `INFO PLAYCOUNT` as-is. */
	play_count: number | null
	/** `INFO BITRATE` (bps) converted to kbps (decision D8). */
	bitrate: number | null
	/** `INFO IMPORT_DATE`, normalized from `YYYY/M/D` to RFC3339 (decision D9). */
	date_added: string | null
	/** `INFO LAST_PLAYED`, normalized from `YYYY/M/D` to RFC3339 (decision D9). */
	last_played: string | null
	genre: string | null
	label: string | null
	/** `ENTRY AUDIO_ID`: Traktor's stable identifier, kept for the exporter. */
	audio_id: string | null
	/** `INFO COVERARTID`: artwork reference, kept for the exporter. */
	coverart_id: string | null
	/** `INFO FILESIZE` in KB. No Harmony column. */
	filesize_kb: number | null
	/** `INFO RELEASE_DATE` as Traktor wrote it (`YYYY/M/D`). No Harmony column. */
	release_date: string | null
	/** `INFO PLAYTIME` in seconds. No Harmony column. */
	playtime_s: number | null
	cues: TraktorMappedCue[]
}

/** A playlist entry resolved against the parsed collection. */
export interface TraktorMappedPlaylistEntry {
	key: string
	path: string
	resolved: boolean
}

/** A node of the mapped playlist tree. */
export interface TraktorMappedPlaylistNode {
	name: string
	kind: TraktorNodeKind
	uuid: string | null
	search_query: string | null
	entries: TraktorMappedPlaylistEntry[]
	children: TraktorMappedPlaylistNode[]
}

/** Aggregate counts of a dry run. Mirrors `ImportTotals` in `mapper.rs`. */
export interface TraktorImportTotals {
	tracks: number
	cues: number
	memory_cues: number
	hot_cues: number
	loops: number
	grids: number
}

/** Playlist node counts by type (the virtual `$ROOT` is not counted). */
export interface TraktorPlaylistTypeCounts {
	folders: number
	playlists: number
	smartlists: number
}

/** A track-attributed warning. Mirrors `TrackWarning` in `mapper.rs`. */
export interface TraktorTrackWarning {
	file_path: string
	title: string | null
}

/** An `INFO KEY` value that no notation could resolve. */
export interface TraktorUnresolvedKeyWarning {
	file_path: string
	title: string | null
	raw_key: string
}

/** A cue whose Traktor `TYPE` has no Harmony equivalent and was kept as a memory cue. */
export interface TraktorUnsupportedCueTypeWarning {
	file_path: string
	traktor_type: number
	position_ms: number
}

/** A playlist `PRIMARYKEY` that does not resolve to a parsed track. */
export interface TraktorUnresolvedPlaylistReferenceWarning {
	playlist: string
	key: string
}

/** Everything the dry run could not map cleanly. Mirrors `ImportWarnings`. */
export interface TraktorImportWarnings {
	tracks_without_grid: TraktorTrackWarning[]
	tracks_without_tempo: TraktorTrackWarning[]
	tracks_without_key: TraktorTrackWarning[]
	unresolved_keys: TraktorUnresolvedKeyWarning[]
	collapsed_cue_duplicates: number
	unsupported_cue_types: TraktorUnsupportedCueTypeWarning[]
	unresolved_playlist_references: TraktorUnresolvedPlaylistReferenceWarning[]
}

/**
 * How many mapped tracks carried each `INFO` field Harmony can store.
 * Mirrors `MappedFieldCounts` in `mapper.rs`.
 */
export interface TraktorMappedFieldCounts {
	rating: number
	play_count: number
	bitrate: number
	date_added: number
	last_played: number
	genre: number
	label: number
}

/**
 * How many mapped tracks carried each field Traktor wrote but Harmony has no column
 * for. Mirrors `NotPersistedCounts` in `mapper.rs`; nothing here is silently dropped.
 */
export interface TraktorNotPersistedCounts {
	/** Tracks with a Traktor `TEMPO BPM` (never written to `tracks.bpm`, decision D10). */
	tempo_bpm: number
	/** Tracks with `INFO FILESIZE` (no Harmony column). */
	filesize: number
	/** Tracks with `INFO RELEASE_DATE` (no Harmony column). */
	release_date: number
	/** Tracks with `INFO PLAYTIME` (no Harmony column). */
	playtime: number
	/** Tracks with an `ENTRY AUDIO_ID` (preserved for the exporter). */
	audio_id: number
	/** Tracks with an `INFO COVERARTID` (preserved for the exporter). */
	coverart_id: number
}

/**
 * The dry-run report. Mirrors `ImportReport` in `services/traktor/mapper.rs`
 * (named `TraktorImportReport` in TypeScript to avoid a generic global name).
 */
export interface TraktorImportReport {
	nml_version: string | null
	totals: TraktorImportTotals
	/** Field census of what Harmony will store. */
	mapped_fields: TraktorMappedFieldCounts
	/** Field census of what Harmony has no column for. */
	not_persisted: TraktorNotPersistedCounts
	playlists_by_type: TraktorPlaylistTypeCounts
	warnings: TraktorImportWarnings
}

/**
 * The full dry-run result: what would be imported and what would not.
 * Mirrors `ImportPlan` in `mapper.rs`.
 */
export interface TraktorImportPlan {
	tracks: TraktorMappedTrack[]
	playlists: TraktorMappedPlaylistNode[]
	report: TraktorImportReport
}

/**
 * A Traktor entry that could not be imported, with the reason it was skipped.
 * `reason` is one of `"file-not-found"`, `"location-unresolved"`, `"hash-failed"` or `"metadata-failed"`.
 */
export interface TraktorUnmatchedTrack {
	file_path: string
	title: string | null
	reason: string
}

/**
 * The result of a real import: the dry-run report plus what actually happened.
 * Mirrors `TraktorImportOutcome` in `services/traktor_import.rs`.
 */
export interface TraktorImportOutcome {
	dry_run: TraktorImportReport
	/** Traktor entries already in Harmony (matched by file path, or content hash under another path). */
	matched: number
	/** Traktor entries whose audio file was ingested from disk in this run. */
	ingested: number
	/** Cues persisted across all touched tracks. */
	cues_written: number
	/** Beat grids written across all touched tracks. */
	grids_written: number
	/** Keys written across all touched tracks. */
	keys_written: number
	/** Tracks that received at least one mapped `INFO` field. */
	fields_written: number
	/** Entries that were reported and skipped without creating a row. */
	unmatched: TraktorUnmatchedTrack[]
	/** Playlists and folders created or reused by this run (folders included). */
	playlists_imported: number
	/** Members actually written across every imported playlist. */
	playlist_tracks_written: number
	/** Playlist entries whose audio file is not in Harmony (skipped from membership). */
	unresolved_playlist_entries: number
	/** Traktor-internal playlist names skipped together with their whole subtree. */
	skipped_internal_playlists: string[]
}
