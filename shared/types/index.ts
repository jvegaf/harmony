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

export interface Track {
	id: string
	file_path: string
	file_hash: string | null

	// Metadata
	title: string | null
	artist: string | null
	album: string | null
	year: number | null
	genre: string | null
	label: string | null
	catalog_number: string | null

	// Audio properties
	duration_ms: number
	bpm: number | null
	key: string | null
	bitrate: number | null
	sample_rate: number | null
	format: string

	// Analysis metadata
	analysis_source: string | null
	waveform_data: number[] | null

	// User data
	rating: number
	play_count: number

	// Timestamps
	date_added: string
	date_modified: string
	last_played: string | null

	// External references
	rekordbox_id: string | null
	// Store page URL (Beatport/Bandcamp/Traxsource), persisted in the audio file's ID3v2 WOAR frame
	url: string | null

	// Album artwork
	artwork_path: string | null
	artwork_source: ArtworkSource | null

	// Track color (Rekordbox-compatible)
	color: TrackColor | null

	// Library root association
	library_root_id: string | null
	relative_path: string | null

	// Beat grid: a (bpm, anchor, source) triple, kept separate from `bpm` above
	grid_bpm: number | null
	grid_anchor_ms: number | null
	grid_source: string | null

	// Related data
	tags: Tag[]
}

export interface TrackFilter {
	search?: string
	tag_ids?: string[]
	tag_filter_mode?: TagFilterMode
	playlist_id?: string
	bpm_min?: number
	bpm_max?: number
	key?: string
}

export interface TrackUpdate {
	title?: string
	artist?: string
	album?: string
	year?: number
	genre?: string
	label?: string
	url?: string | null
	bpm?: number
	key?: string
	rating?: number
}

/** Embedded audio artwork payload accepted by the desktop metadata patch command. */
export interface EmbeddedArtwork {
	mime_type: string
	data: number[]
}

/**
 * Single-track metadata patch. Omitted keys are unchanged; null explicitly clears nullable values.
 * Rating uses 0 as its clear value, and embedded artwork is written into the audio file.
 */
export interface TrackMetadataPatch {
	title?: string | null
	artist?: string | null
	album?: string | null
	year?: number | null
	genre?: string | null
	label?: string | null
	catalog_number?: string | null
	url?: string | null
	bpm?: number | null
	key?: string | null
	rating?: number
	embedded_artwork?: EmbeddedArtwork | null
}

export interface ImportResult {
	tracks: Track[]
	failed_count: number
	errors: string[]
}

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
 * Payload of the `library-artwork-ready` event: the deferred artwork worker
 * finished a track, so the frontend can patch its row without a refetch.
 */
export interface LibraryArtworkReady {
	track_id: string
	artwork_path: string
}

// =============================================================================
// Duplicate Track Detection Types
// =============================================================================

export interface DuplicateTrack {
	new_file_path: string
	new_file_hash: string
	existing_track: Track
}

export interface ImportResultWithDuplicates {
	tracks: Track[]
	failed_count: number
	errors: string[]
	duplicates: DuplicateTrack[]
}

export type DuplicateResolutionAction = 'skip' | 'update_path' | 'replace'

export type DuplicateResolution =
	| { action: 'skip' }
	| { action: 'update_path'; new_path: string }
	| { action: 'replace'; new_path: string; new_hash: string }

export interface FileMatchResult {
	matches: boolean
	original_hash: string | null
	new_hash: string
	format_valid: boolean
}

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

export interface TagCategory {
	id: string
	name: string
	color: string | null
	sort_order: number
	tags: Tag[]
}

export interface Tag {
	id: string
	category_id: string
	name: string
	color: string | null
	sort_order: number
}

export type TagSelectionState = 'active' | 'inactive' | 'mixed'

export type TagFilterMode = 'and' | 'or'

// =============================================================================
// Playlist Types
// =============================================================================

export interface Playlist {
	id: string
	name: string
	parent_id: string | null
	is_folder: boolean
	is_smart: boolean
	smart_rules: string | null
	sort_order: number
	date_created: string
	date_modified: string
	track_count: number
	context: ActiveView
}

/** The first few distinct release covers for a playlist, for 2x2 mosaic thumbnails. */
export interface PlaylistCoverArt {
	playlist_id: string
	artwork_urls: string[]
}

export type MoveConflictResolution = 'overwrite' | 'merge'

export interface MoveConflict {
	movingItem: Playlist
	existingItem: Playlist
}

export interface MovePlaylistResult {
	playlist: Playlist
	nestedConflicts: MoveConflict[]
}

export interface AddToPlaylistResult {
	playlist: Playlist
	added: number
	alreadyPresent: number
}

// =============================================================================
// Smart Playlist Types
// =============================================================================

export type MatchMode = 'all' | 'any'

export type TextOperator =
	| 'contains'
	| 'not_contains'
	| 'equals'
	| 'not_equals'
	| 'starts_with'
	| 'ends_with'
	| 'is_empty'
	| 'is_not_empty'

export type NumericOperator = 'equals' | 'not_equals' | 'greater_than' | 'less_than' | 'in_range'

export type DateOperator = 'in_last_days' | 'not_in_last_days' | 'before' | 'after' | 'is_empty' | 'is_not_empty'

export type EnumOperator = 'equals' | 'not_equals' | 'is_empty' | 'is_not_empty'

export type TagOperator = 'has_any' | 'has_all' | 'has_none'

export type SmartCondition =
	| { type: 'text'; field: string; operator: TextOperator; value?: string }
	| { type: 'numeric'; field: string; operator: NumericOperator; value?: number; value2?: number }
	| { type: 'date'; field: string; operator: DateOperator; value?: string }
	| { type: 'enum'; field: string; operator: EnumOperator; value?: string }
	| { type: 'tags'; operator: TagOperator; tag_ids: string[] }

export type SmartSortDirection = 'ascending' | 'descending'

export interface SmartLimit {
	count: number
	sort_field: string
	sort_direction: SmartSortDirection
}

export interface SmartRules {
	match_mode: MatchMode
	conditions: SmartCondition[]
	limit?: SmartLimit
}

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

export type CueType = 'memory' | 'hot' | 'loop'

export interface Cue {
	id: string
	track_id: string
	position_ms: number
	cue_type: CueType
	loop_end_ms: number | null
	hot_cue_index: number | null
	name: string | null
	color: string | null
}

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
	| 'bitrate'
	| 'year'
	| 'date_added'
	| 'tags'
	| 'rating'
	| 'provider'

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

export interface UsbDevice {
	id: string
	name: string
	mount_point: string
	/** Volume UUID for stable identification across reconnections (platform-specific) */
	volume_uuid: string | null
	total_space_bytes: number
	available_space_bytes: number
	is_removable: boolean
	file_system: string
	disk_kind: string
}

// =============================================================================
// Settings Types
// =============================================================================

export type Theme = 'light' | 'dark' | 'system'

export type AccentColor =
	| 'blue'
	| 'indigo'
	| 'violet'
	| 'purple'
	| 'pink'
	| 'rose'
	| 'orange'
	| 'amber'
	| 'emerald'
	| 'teal'

export type Font = 'system' | 'inter' | 'nunito' | 'open-sans' | 'fira-code' | 'ibm-plex-mono' | 'source-code-pro'

export type Language =
	| 'en'
	| 'ja'
	| 'nl'
	| 'fr'
	| 'de'
	| 'es'
	| 'it'
	| 'sv'
	| 'ko'
	| 'pt'
	| 'zh'
	| 'uk'
	| 'ro'
	| 'pl'
	| 'tr'

export type KeyNotationFormat = 'standard' | 'camelot' | 'openkey'

export type LibraryOrganization = 'date' | 'genre'

export type DateFormat = 'locale' | 'iso' | 'us' | 'eu' | 'dot'

export type ExportFormat = 'pdb' | 'device_library_plus'

export type BackupFrequency = 'daily' | 'weekly' | 'monthly' | 'never'

export type SettingsPage =
	| 'general'
	| 'appearance'
	| 'library'
	| 'sound'
	| 'diagnostics'
	| 'about'
	| 'tagger'
	| 'traktor'

export type FollowCheckCadence = 'on-launch' | 'hourly' | 'daily' | 'manual'
export type AutoFollowOnImport = 'off' | 'artist' | 'label' | 'both'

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
}

export interface AudioDevice {
	name: string
	isDefault: boolean
	isBuiltIn: boolean
}

// =============================================================================
// Diagnostics Types
// =============================================================================

export type DiagnosticLevel = 'error' | 'warning'

export interface DiagnosticEntry {
	id: string
	timestamp: string
	level: DiagnosticLevel
	category: string
	message: string
	details: string | null
}

export interface SystemInfo {
	osName: string
	osVersion: string
	cpuBrand: string
	cpuCores: number
	totalMemoryBytes: number
	usedMemoryBytes: number
	dataDirSizeBytes: number | null
	databaseSizeBytes: number | null
}

export interface DiagnosticsReport {
	appVersion: string
	generatedAt: string
	systemInfo: SystemInfo
	entries: DiagnosticEntry[]
}

// =============================================================================
// Export Types
// =============================================================================

export type ExportStatus = 'pending' | 'copying' | 'generating_database' | 'completed' | 'failed'

export interface ExportProgress {
	status: ExportStatus
	current_file: string | null
	files_copied: number
	files_total: number
	bytes_copied: number
	bytes_total: number
}

export interface ExportRequest {
	device_id: string
	mount_point: string
	device_name: string
	playlist_ids: string[]
	enable_sync: boolean
	use_device_library_plus: boolean
}

export interface ExportResult {
	success: boolean
	tracks_copied: number
	tracks_skipped: number
	errors: string[]
}

export interface DeviceExport {
	id: string
	device_id: string
	device_name: string
	playlist_id: string
	last_export_at: string
	sync_enabled: boolean
}

export type CheckpointState =
	| { type: 'copying'; current_track_id: string | null; bytes_copied: number }
	| { type: 'generating_pdb' }

export interface ExportCheckpoint {
	id: string
	device_id: string
	device_name: string
	started_at: string
	state: CheckpointState
	playlist_ids: string[]
	tracks_completed: string[]
	tracks_failed: [string, string][]
	last_updated_at: string
}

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

export type FollowType = 'artist' | 'label'

export type SourceType = 'bandcamp' | 'soundcloud' | 'youtube' | 'discogs' | 'other'

export interface FollowedSource {
	id: string
	url: string
	sourceType: SourceType
	followType: FollowType
	name: string | null
	artworkUrl: string | null
	artworkPath: string | null
	enabled: boolean
	dateAdded: string
	dateModified: string
	lastCheckedAt: string | null
	health: string
	lastError: string | null
	newCount: number
	lastReleaseAt: string | null
}

export interface FollowedSourceCreate {
	url: string
	sourceType?: SourceType
	followType?: FollowType
	name?: string | null
	artworkUrl?: string | null
}

export interface SourceCheckResult {
	sourceId: string
	name: string | null
	newCount: number
	health: string
	error: string | null
}

export interface FollowedReleasesFound {
	totalNew: number
	bySource: SourceCheckResult[]
	releaseIds: string[]
	checkedAt: string
}

// =============================================================================
// Purchased collection (linked Bandcamp fan accounts + owned items)
// =============================================================================

/** A linked collection account: the synced row + device-local refresh state + item count. */
export interface CollectionAccount {
	id: string
	url: string
	sourceType: string
	externalId: string | null
	username: string | null
	name: string | null
	avatarUrl: string | null
	enabled: boolean
	dateAdded: string
	dateModified: string
	lastCheckedAt: string | null
	health: string
	lastError: string | null
	itemCount: number
}

/** One owned item (album or single-track purchase) for the Purchased view. */
export interface CollectionItem {
	id: string
	accountId: string
	sourceType: string
	itemType: 'album' | 'track'
	url: string
	externalId: string | null
	artist: string | null
	title: string | null
	artworkUrl: string | null
	purchasedAt: string | null
	dateAdded: string
	/** The local release this purchase corresponds to (by URL identity), if any. */
	matchedReleaseId: string | null
}

/** Derived ownership id-sets. `ownedTrackIds` holds only individually purchased tracks —
 *  a track inside a fully-owned release is implied by its release. */
export interface CollectionOwnership {
	fullyOwnedReleaseIds: string[]
	partiallyOwnedReleaseIds: string[]
	ownedTrackIds: string[]
}

/** One purchase's presence in the local track library (desktop gap view; fuzzy match). */
export interface CollectionGapItem {
	item: CollectionItem
	inLibrary: boolean
}

export interface AccountRefreshResult {
	accountId: string
	name: string | null
	newItems: number
	health: string
	error: string | null
}

export interface CollectionRefreshSummary {
	totalNew: number
	byAccount: AccountRefreshResult[]
	checkedAt: string
}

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

export type BackupStatus =
	| 'pending'
	| 'reading_data'
	| 'collecting_artwork'
	| 'writing_file'
	| 'restoring_data'
	| 'restoring_artwork'
	| 'completed'

export interface BackupProgress {
	status: BackupStatus
}

// =============================================================================
// Tagger Types
// =============================================================================

/**
 * A single metadata candidate returned by a tagger provider search.
 *
 * Mirrors `models/tagger.rs` in snake_case. Optional fields are `T | null`
 * because serde emits `null` for `None`, never `undefined`.
 */
export interface TagCandidate {
	provider: string
	title: string
	version: string | null
	artists: string[]
	album: string | null
	label: string | null
	catalog_number: string | null
	genre: string | null
	release_date: string | null
	bpm: number | null
	key: string | null
	duration_ms: number | null
	isrc: string | null
	track_number: number | null
	artwork_url: string | null
	url: string
	provider_track_id: string | null
	provider_release_id: string | null
}

/** `ScoredTagCandidate` is `#[serde(flatten)]` + `similarity_score`, so the wire shape is flat. */
export interface ScoredTagCandidate extends TagCandidate {
	similarity_score: number
}

/** A provider that failed during a ranked search; the others still contributed. */
export interface ProviderError {
	provider: string
	error: string
}

/** Best-N candidates for the user to choose from, plus any provider failures. */
export interface RankedSearchResult {
	candidates: ScoredTagCandidate[]
	errors: ProviderError[]
}

// =============================================================================
// Beatport Recommendations Types
// =============================================================================

/**
 * One "similar tracks" recommendation from Beatport's catalog API.
 *
 * Mirrors `models/recommendations.rs` in snake_case. Optional fields are
 * `T | null` because serde emits `null` for `None`, never `undefined`.
 */
export interface BeatportRecommendation {
	/** Beatport numeric track id — also the identity of the row. */
	track_id: number
	track_name: string
	mix_name: string | null
	track_length_ms: number | null
	bpm: number | null
	/** Long-form key as Beatport reports it (`"Bb Minor"`), not Harmony's notation. */
	key: string | null
	key_camelot: string | null
	isrc: string | null
	track_number: number | null
	/** Waveform image URL (not audio), pre-resolved to a fixed display size. */
	track_waveform_url: string | null
	/** Preview sample mp3 URL, trimmed to `sample_start_ms`..`sample_end_ms`. */
	sample_url: string | null
	sample_start_ms: number | null
	sample_end_ms: number | null
	artists: BeatportArtist[]
	genre: BeatportGenre | null
	release: BeatportRelease | null
	label: BeatportNamedEntity | null
}

/** An artist credit on a recommendation. */
export interface BeatportArtist {
	id: number | null
	name: string | null
	/** Credit role as Beatport reports it; the wire key is `type`. */
	type: string | null
}

/** A genre with its optional sub-genre and top-level category. */
export interface BeatportGenre {
	id: number | null
	name: string | null
	/** May arrive as `{ id: null, name: null }` rather than being absent. */
	sub_genre: BeatportNamedEntity | null
	category: BeatportNamedEntity | null
}

/** A plain `{id, name}` reference: genre sub-category, category and label share it. */
export interface BeatportNamedEntity {
	id: number | null
	name: string | null
}

/** The release a recommendation belongs to. */
export interface BeatportRelease {
	id: number | null
	name: string | null
	/** Artwork URL already resolved by the backend to `…/image_size/800x800/….jpg`. */
	image_url: string | null
	catalog_number: string | null
	/** `"2025-10-17T00:00:00"` — no timezone marker; read the leading YYYY-MM-DD. */
	release_date: string | null
}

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
