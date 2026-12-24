<script lang="ts">
	import { open } from '@tauri-apps/plugin-dialog'
	import { readFile } from '@tauri-apps/plugin-fs'
	import { openUrl } from '@tauri-apps/plugin-opener'
	import { untrack } from 'svelte'
	import { get } from 'svelte/store'
	import { currentTrack } from '$shared/stores/player'
	import { translate } from '$shared/i18n'
	import type { EmbeddedArtwork, Tag, TagCategory, Track, TrackMetadataPatch } from '$shared/types'
	import { formatBitrate, withNativeDialog } from '$shared/utils'
	import { saveTrackMetadata, type HarmonyArtworkChange } from '$lib/services/trackMetadataSave'
	import { libraryStore } from '$lib/stores/library'
	import { uiLayoutStore } from '$lib/stores/uiLayout'
	import AlbumArt from '$lib/components/common/AlbumArt.svelte'
	import Button from '$lib/components/common/Button.svelte'
	import ConfirmModal from '$lib/components/common/ConfirmModal.svelte'
	import IconButton from '$lib/components/common/IconButton.svelte'
	import Text from '$lib/components/common/Text.svelte'
	import Tooltip from '$lib/components/common/Tooltip.svelte'

	type Props = {
		tagCategories: TagCategory[]
	}

	let { tagCategories }: Props = $props()

	const nullableFields: EditableField[] = [
		'title',
		'artist',
		'album',
		'year',
		'genre',
		'label',
		'catalog_number',
		'url',
		'bpm',
		'key',
	]
	const fieldLabels: Record<EditableField, string> = {
		title: 'title',
		artist: 'artist',
		album: 'album',
		year: 'year',
		genre: 'genre',
		label: 'label',
		catalog_number: 'catalogNumber',
		url: 'url',
		bpm: 'bpm',
		key: 'key',
	}
	// Button.svelte does not forward event handlers or aria-* attributes, so the artwork
	// actions use native buttons with its secondary/sm styling to expose the tooltip.
	const artworkActionClass =
		'inline-flex items-center justify-center font-medium rounded-md transition-[background-color,color,filter,opacity] duration-150 hover:cursor-pointer focus:ring-1 focus:ring-brand-primary focus:outline-none disabled:opacity-50 disabled:cursor-not-allowed bg-surface-2 text-text-primary hover:brightness-95 px-2.5 py-1.5 text-xs'
	const imageMimes: Record<string, string> = {
		bmp: 'image/bmp',
		gif: 'image/gif',
		jpeg: 'image/jpeg',
		jpg: 'image/jpeg',
		png: 'image/png',
		webp: 'image/webp',
	}

	type EditableField =
		| 'title'
		| 'artist'
		| 'album'
		| 'year'
		| 'genre'
		| 'label'
		| 'catalog_number'
		| 'url'
		| 'bpm'
		| 'key'

	// The panel follows currentTrack, but keeps showing the last loaded track
	// while a discard confirmation is pending.
	let displayedTrack = $state<Track | null>(get(currentTrack))
	let pendingChange = $state<{ track: Track | null } | null>(null)

	let draft = $state<Partial<Record<EditableField, string>>>({})
	let clearedFields = $state<EditableField[]>([])
	let selectedTagIds = $state<string[] | null>(null)
	let harmonyArtwork = $state<HarmonyArtworkChange>({ type: 'unchanged' })
	let embeddedArtwork = $state<EmbeddedArtwork | null>(null)
	let embeddedArtworkCleared = $state(false)
	let pendingRating = $state<number | null>(null)
	let artworkTooltipVisible = $state(false)
	let saving = $state(false)
	let validationError = $state<string | null>(null)
	let saveErrors = $state<string[]>([])

	const maxGenreSuggestions = 8
	const genreListboxId = 'genre-suggestions'
	let genreSuggestionsOpen = $state(false)
	let highlightedGenreIndex = $state(-1)
	let genreWrapper: HTMLDivElement | undefined = $state()
	let genresLoading = false

	const genreQuery = $derived(fieldValue('genre').trim().toLocaleLowerCase())
	const visibleGenreSuggestions = $derived.by(() => {
		const query = genreQuery
		return $libraryStore.genres
			.filter((genre) => genre.toLocaleLowerCase().includes(query))
			.filter((genre) => genre.toLocaleLowerCase() !== query)
			.slice(0, maxGenreSuggestions)
	})
	const genreListVisible = $derived(genreSuggestionsOpen && visibleGenreSuggestions.length > 0)
	const activeGenreOptionId = $derived(
		genreListVisible && highlightedGenreIndex >= 0 && highlightedGenreIndex < visibleGenreSuggestions.length
			? `genre-suggestion-${highlightedGenreIndex}`
			: undefined
	)

	$effect(() => {
		if (!genreSuggestionsOpen) return
		function handleOutsidePointerDown(event: PointerEvent) {
			if (event.target instanceof Node && !genreWrapper?.contains(event.target)) closeGenreSuggestions()
		}
		window.addEventListener('pointerdown', handleOutsidePointerDown)
		return () => window.removeEventListener('pointerdown', handleOutsidePointerDown)
	})

	async function ensureGenreSuggestions() {
		if (genresLoading) return
		genresLoading = true
		try {
			await libraryStore.ensureGenres()
		} catch {
			// Suggestions are optional: keep the input usable when the lookup fails.
		} finally {
			genresLoading = false
		}
	}

	function closeGenreSuggestions() {
		genreSuggestionsOpen = false
		highlightedGenreIndex = -1
	}

	function handleGenreFocus() {
		genreSuggestionsOpen = true
		highlightedGenreIndex = -1
		void ensureGenreSuggestions()
	}

	function handleGenreInput(value: string) {
		setField('genre', value)
		genreSuggestionsOpen = true
		highlightedGenreIndex = -1
		if ($libraryStore.genres.length === 0) void ensureGenreSuggestions()
	}

	function selectGenreSuggestion(genre: string) {
		setField('genre', genre)
		closeGenreSuggestions()
	}

	function moveGenreHighlight(delta: number) {
		const count = visibleGenreSuggestions.length
		if (count === 0) {
			void ensureGenreSuggestions()
			return
		}
		genreSuggestionsOpen = true
		highlightedGenreIndex =
			highlightedGenreIndex < 0 ? (delta > 0 ? 0 : count - 1) : (highlightedGenreIndex + delta + count) % count
	}

	function handleGenreKeydown(event: KeyboardEvent) {
		switch (event.key) {
			case 'ArrowDown':
				event.preventDefault()
				event.stopPropagation()
				moveGenreHighlight(1)
				break
			case 'ArrowUp':
				event.preventDefault()
				event.stopPropagation()
				moveGenreHighlight(-1)
				break
			case 'Enter':
				if (genreListVisible) {
					event.preventDefault()
					event.stopPropagation()
					if (highlightedGenreIndex >= 0 && highlightedGenreIndex < visibleGenreSuggestions.length) {
						selectGenreSuggestion(visibleGenreSuggestions[highlightedGenreIndex])
					} else {
						closeGenreSuggestions()
					}
				}
				break
			case 'Escape':
				if (genreSuggestionsOpen) {
					event.preventDefault()
					event.stopPropagation()
					closeGenreSuggestions()
				}
				break
			case 'Tab':
				closeGenreSuggestions()
				break
		}
	}

	$effect(() => {
		const playing = $currentTrack
		untrack(() => {
			if (playing?.id === displayedTrack?.id) {
				pendingChange = null
				return
			}
			if (hasChanges) {
				pendingChange = { track: playing }
			} else {
				loadTrack(playing)
			}
		})
	})

	const track = $derived(displayedTrack)
	const currentRating = $derived(pendingRating ?? track?.rating ?? 0)
	const hasHarmonyTags = $derived((track?.tags.length ?? 0) > 0)
	const artworkTooltipLines = $derived.by(() => {
		const lines = [$translate('modals.trackMetadata.artworkHint')]
		if (harmonyArtwork.type === 'set') lines.push(harmonyArtwork.filePath)
		else if (harmonyArtwork.type === 'clear' || embeddedArtworkCleared)
			lines.push($translate('modals.trackMetadata.artworkWillClear'))
		if (embeddedArtwork) lines.push($translate('modals.trackMetadata.artworkReady'))
		return lines
	})

	const allTags = $derived.by(() => {
		if (!track) return []
		const knownIds = new Set(tagCategories.flatMap((category) => category.tags.map((tag) => tag.id)))
		const existingUnlisted = track.tags.filter((tag) => !knownIds.has(tag.id))
		return [...tagCategories.flatMap((category) => category.tags), ...existingUnlisted]
	})
	const hasChanges = $derived.by(() => {
		if (!track) return false
		const patch = buildPatch()
		return (
			Object.keys(patch).length > 0 ||
			!sameIds(
				selectedTagIds ?? track.tags.map((tag) => tag.id),
				track.tags.map((tag) => tag.id)
			) ||
			harmonyArtwork.type !== 'unchanged' ||
			embeddedArtwork !== null ||
			embeddedArtworkCleared
		)
	})

	function loadTrack(next: Track | null) {
		closeGenreSuggestions()
		displayedTrack = next
		draft = {}
		clearedFields = []
		selectedTagIds = null
		harmonyArtwork = { type: 'unchanged' }
		embeddedArtwork = null
		embeddedArtworkCleared = false
		pendingRating = null
		validationError = null
		saveErrors = []
		pendingChange = null
	}

	function sameIds(left: string[], right: string[]): boolean {
		return left.length === right.length && left.every((id) => right.includes(id))
	}

	function setField(field: EditableField, value: string) {
		draft = { ...draft, [field]: value }
		clearedFields = clearedFields.filter((cleared) => cleared !== field)
	}

	function clearField(field: EditableField) {
		clearedFields = clearedFields.includes(field) ? clearedFields : [...clearedFields, field]
	}

	function fieldValue(field: EditableField): string {
		if (!track) return ''
		if (clearedFields.includes(field)) return ''
		const draftValue = draft[field]
		if (draftValue !== undefined) return draftValue
		const original = track[field]
		return original === null ? '' : String(original)
	}

	function buildPatch(): TrackMetadataPatch {
		const patch: TrackMetadataPatch = {}
		if (!track) return patch
		for (const field of nullableFields) {
			if (clearedFields.includes(field)) {
				Object.assign(patch, { [field]: null })
				continue
			}
			const draftValue = draft[field]
			if (draftValue === undefined) continue
			const original = track[field]
			const originalValue = original === null ? '' : String(original)
			if (draftValue === originalValue) continue
			if (field === 'year' || field === 'bpm') {
				if (draftValue.trim() === '') continue
				const value = Number(draftValue)
				if (Number.isFinite(value)) Object.assign(patch, { [field]: value })
			} else {
				Object.assign(patch, { [field]: draftValue })
			}
		}
		return patch
	}

	function validatePatch(): string[] {
		const errors: string[] = []
		for (const field of ['year', 'bpm'] as const) {
			const draftValue = draft[field]
			if (clearedFields.includes(field) || draftValue === undefined || draftValue.trim() === '') continue
			const value = Number(draftValue)
			if (!Number.isFinite(value) || (field === 'year' && (!Number.isInteger(value) || value < 0))) {
				errors.push(get(translate)(`modals.trackMetadata.invalid.${field}`))
			}
		}
		return errors
	}

	function toggleTag(tag: Tag, checked: boolean) {
		if (!track) return
		const currentIds = selectedTagIds ?? track.tags.map((item) => item.id)
		selectedTagIds = checked
			? currentIds.includes(tag.id)
				? currentIds
				: [...currentIds, tag.id]
			: currentIds.filter((id) => id !== tag.id)
	}

	async function chooseImage(): Promise<{ path: string; artwork: EmbeddedArtwork } | null> {
		const selected = await withNativeDialog(() =>
			open({
				multiple: false,
				title: get(translate)('modals.trackMetadata.chooseArtwork'),
				filters: [{ name: 'Image files', extensions: Object.keys(imageMimes) }],
			})
		)
		if (typeof selected !== 'string') return null

		const extension =
			selected
				.split(/[./\\]/)
				.pop()
				?.toLowerCase() ?? ''
		const mimeType = imageMimes[extension]
		if (!mimeType) throw new Error(get(translate)('modals.trackMetadata.invalidImage'))

		const bytes = await readFile(selected)
		if (bytes.length === 0) throw new Error(get(translate)('modals.trackMetadata.invalidImage'))
		const buffer = new ArrayBuffer(bytes.byteLength)
		new Uint8Array(buffer).set(bytes)
		const bitmap = await createImageBitmap(new Blob([buffer], { type: mimeType }))
		bitmap.close()

		return { path: selected, artwork: { mime_type: mimeType, data: Array.from(bytes) } }
	}

	async function handleSelectArtwork() {
		validationError = null
		try {
			const selected = await chooseImage()
			if (selected) {
				harmonyArtwork = { type: 'set', filePath: selected.path }
				embeddedArtwork = selected.artwork
				embeddedArtworkCleared = false
			}
		} catch (error) {
			validationError = error instanceof Error ? error.message : String(error)
		}
	}

	async function submitPatch(
		current: Track,
		patch: TrackMetadataPatch,
		tagIds: string[] = selectedTagIds ?? current.tags.map((tag) => tag.id),
		artwork: HarmonyArtworkChange = harmonyArtwork
	): Promise<{ errors: string[] } | null> {
		if (saving) return null
		saving = true
		validationError = null
		saveErrors = []
		try {
			const result = await saveTrackMetadata(current, patch, tagIds, artwork)
			saveErrors = result.errors
			if (displayedTrack?.id === current.id) {
				const refreshed = get(libraryStore).tracks.find((item) => item.id === current.id)
				if (refreshed) displayedTrack = refreshed
			}
			return result
		} catch (error) {
			saveErrors = [error instanceof Error ? error.message : String(error)]
			return null
		} finally {
			saving = false
		}
	}

	async function handleSave() {
		if (!track || saving) return
		const current = track
		const patch = buildPatch()
		const validationErrors = validatePatch()
		if (validationErrors.length > 0) {
			validationError = validationErrors.join(' ')
			return
		}
		if (embeddedArtwork) patch.embedded_artwork = embeddedArtwork
		else if (embeddedArtworkCleared) patch.embedded_artwork = null
		if (Object.keys(patch).length === 0 && !hasChanges) return

		const result = await submitPatch(current, patch)
		if (result && displayedTrack?.id === current.id) {
			draft = {}
			clearedFields = []
			selectedTagIds = null
			harmonyArtwork = { type: 'unchanged' }
			embeddedArtwork = null
			embeddedArtworkCleared = false
		}
	}

	async function handleRatingChange(nextRating: number) {
		if (!track || saving || nextRating === currentRating) return
		const current = track
		pendingRating = nextRating
		const result = await submitPatch(
			current,
			{ rating: nextRating },
			current.tags.map((tag) => tag.id),
			{ type: 'unchanged' }
		)
		if (result && result.errors.length === 0 && displayedTrack?.id === current.id) {
			const refreshed = get(libraryStore).tracks.find((item) => item.id === current.id)
			if (!refreshed) displayedTrack = { ...current, rating: nextRating }
		}
		pendingRating = null
	}

	function formatDuration(milliseconds: number): string {
		const seconds = Math.floor(milliseconds / 1000)
		return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`
	}

	function formatDate(value: string | null): string {
		if (!value) return get(translate)('common.unknown')
		const date = new Date(value)
		return Number.isNaN(date.getTime()) ? value : date.toLocaleString()
	}

	const readOnlyProperties = $derived(
		track
			? [
					{ key: 'duration', value: formatDuration(track.duration_ms) },
					{ key: 'format', value: track.format },
					{ key: 'bitrate', value: formatBitrate(track.bitrate) },
					{
						key: 'sampleRate',
						value: track.sample_rate === null ? $translate('common.unknown') : `${track.sample_rate} Hz`,
					},
					{ key: 'playCount', value: String(track.play_count) },
					{ key: 'dateAdded', value: formatDate(track.date_added) },
					{ key: 'dateModified', value: formatDate(track.date_modified) },
					{ key: 'lastPlayed', value: formatDate(track.last_played) },
					{ key: 'filePath', value: track.file_path },
					{ key: 'analysisSource', value: track.analysis_source ?? $translate('common.unknown') },
					{ key: 'color', value: track.color ?? $translate('common.unknown') },
					{ key: 'rekordboxId', value: track.rekordbox_id ?? $translate('common.unknown') },
				]
			: []
	)

	function handleClose() {
		uiLayoutStore.setRightSidebarVisible(false)
	}
</script>

<div class="flex h-full flex-col border-l border-stroke bg-surface-1">
	<div class="flex items-center justify-between px-4 py-4.5">
		<Text variant="header-2" as="h2">
			{$translate('editor.trackInfo')}
		</Text>
		<Tooltip text={$translate('common.close')} position="bottom" delay={250}>
			<IconButton icon="x" size="sm" onclick={handleClose} />
		</Tooltip>
	</div>

	{#if !track}
		<div class="flex flex-1 items-center justify-center p-4 text-sm text-text-secondary">
			{$translate('player.noTrackSelected')}
		</div>
	{:else}
		<div class="flex-1 space-y-6 overflow-y-auto p-4">
			{#if validationError}
				<p role="alert" class="rounded-md bg-danger/10 p-3 text-sm text-danger">{validationError}</p>
			{/if}
			{#if saveErrors.length > 0}
				<div role="alert" class="rounded-md border border-warning bg-surface-2 p-3 text-sm text-text-primary">
					<p class="font-medium">{$translate('modals.trackMetadata.partialSave')}</p>
					<ul class="mt-1 list-inside list-disc">
						{#each saveErrors as error (error)}
							<li>{error}</li>
						{/each}
					</ul>
					<p class="mt-2 text-text-secondary">{$translate('modals.trackMetadata.partialSaveHint')}</p>
				</div>
			{/if}

			<section class="space-y-3 border-t border-stroke pt-5">
				<Text size="xs" weight="semibold" color="secondary" as="h3">
					{$translate('modals.trackMetadata.artwork')}
				</Text>
				<div class="group relative p-1">
					<AlbumArt size="lg" class="max-w-none!" artworkPath={track.artwork_path} />
					<div
						class="absolute inset-x-3 bottom-3 flex flex-col items-center gap-2 opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100"
					>
						{#if artworkTooltipVisible}
							<div
								id="artwork-tooltip"
								role="tooltip"
								class="max-w-full rounded border border-stroke bg-surface-1 px-2 py-1 text-center text-xs text-text-primary shadow-lg"
							>
								{#each artworkTooltipLines as line (line)}
									<p class="break-all">{line}</p>
								{/each}
							</div>
						{/if}
						<div class="flex flex-wrap justify-center gap-2">
							<button
								type="button"
								class={artworkActionClass}
								disabled={saving}
								aria-describedby="artwork-tooltip"
								onmouseenter={() => (artworkTooltipVisible = true)}
								onmouseleave={() => (artworkTooltipVisible = false)}
								onfocus={() => (artworkTooltipVisible = true)}
								onblur={() => (artworkTooltipVisible = false)}
								onclick={handleSelectArtwork}
							>
								{$translate('modals.trackMetadata.chooseArtwork')}
							</button>
							<button
								type="button"
								class={artworkActionClass}
								disabled={saving || (track.artwork_path === null && harmonyArtwork.type !== 'set')}
								aria-describedby="artwork-tooltip"
								onmouseenter={() => (artworkTooltipVisible = true)}
								onmouseleave={() => (artworkTooltipVisible = false)}
								onfocus={() => (artworkTooltipVisible = true)}
								onblur={() => (artworkTooltipVisible = false)}
								onclick={() => {
									harmonyArtwork = { type: 'clear' }
									embeddedArtwork = null
									embeddedArtworkCleared = true
								}}
							>
								{$translate('modals.trackMetadata.clearArtwork')}
							</button>
							{#if harmonyArtwork.type !== 'unchanged' || embeddedArtwork !== null || embeddedArtworkCleared}
								<button
									type="button"
									class={artworkActionClass}
									disabled={saving}
									aria-describedby="artwork-tooltip"
									onmouseenter={() => (artworkTooltipVisible = true)}
									onmouseleave={() => (artworkTooltipVisible = false)}
									onfocus={() => (artworkTooltipVisible = true)}
									onblur={() => (artworkTooltipVisible = false)}
									onclick={() => {
										harmonyArtwork = { type: 'unchanged' }
										embeddedArtwork = null
										embeddedArtworkCleared = false
									}}
								>
									{$translate('modals.trackMetadata.undoArtworkChange')}
								</button>
							{/if}
						</div>
					</div>
				</div>
			</section>

			{#if hasHarmonyTags}
				<section class="space-y-3 border-t border-stroke pt-5">
					<h3 class="text-sm font-semibold text-text-primary">{$translate('modals.trackMetadata.harmonyTags')}</h3>
					{#if allTags.length === 0}
						<p class="text-sm text-text-secondary">{$translate('modals.trackMetadata.noTags')}</p>
					{:else}
						<div class="max-h-40 space-y-2 overflow-y-auto rounded-md border border-stroke bg-surface-0 p-3">
							{#each allTags as tag (tag.id)}
								<label class="flex items-center gap-2 text-sm text-text-primary">
									<input
										type="checkbox"
										checked={(selectedTagIds ?? track.tags.map((item) => item.id)).includes(tag.id)}
										disabled={saving}
										onchange={(event) => toggleTag(tag, event.currentTarget.checked)}
									/>
									<span>{tag.name}</span>
									<span class="text-xs text-text-tertiary">
										{tagCategories.find((category) => category.id === tag.category_id)?.name ?? ''}
									</span>
								</label>
							{/each}
						</div>
					{/if}
					<p class="text-xs text-text-secondary">{$translate('modals.trackMetadata.harmonyTagsHint')}</p>
				</section>
			{/if}

			<section class="space-y-4 border-t border-stroke pt-5">
				<Text size="xs" weight="semibold" color="secondary" as="h3">
					{$translate('editor.information')}
				</Text>
				<div class="space-y-3">
					{#each nullableFields.filter( (field) => ['title', 'artist', 'album', 'label', 'catalog_number', 'url'].includes(field) ) as field (field)}
						<label class="block space-y-1 text-sm text-text-secondary">
							<span>{$translate(`modals.trackMetadata.fields.${fieldLabels[field]}`)}</span>
							<div class="relative">
								<input
									class="w-full rounded-md border border-stroke bg-surface-0 px-3 py-2 pr-8 text-text-primary outline-none focus:border-brand-primary"
									type="text"
									value={fieldValue(field)}
									oninput={(event) => setField(field, event.currentTarget.value)}
								/>
								{#if fieldValue(field) !== ''}
									<IconButton
										class="absolute top-1/2 right-1.5 -translate-y-1/2"
										icon="x"
										size="sm"
										title={$translate('modals.trackMetadata.clearField')}
										disabled={saving}
										onclick={() => clearField(field)}
									/>
								{/if}
								{#if field === 'url' && fieldValue(field) !== ''}
									<IconButton
										class="absolute top-1/2 right-8 -translate-y-1/2"
										icon="external-link"
										size="sm"
										title={$translate('modals.trackMetadata.openUrl')}
										disabled={saving}
										onclick={() => openUrl(fieldValue(field)).catch(() => {})}
									/>
								{/if}
							</div>
						</label>
					{/each}
				</div>
				<div class="grid grid-cols-3 gap-2">
					{#each nullableFields.filter((field) => ['year', 'bpm', 'key'].includes(field)) as field (field)}
						<label class="min-w-0 space-y-1 text-sm text-text-secondary">
							<span>{$translate(`modals.trackMetadata.fields.${fieldLabels[field]}`)}</span>
							<div class="relative">
								<input
									class="w-full rounded-md border border-stroke bg-surface-0 px-3 py-2 pr-8 text-text-primary outline-none focus:border-brand-primary"
									type={field === 'year' || field === 'bpm' ? 'number' : 'text'}
									step={field === 'bpm' ? 'any' : '1'}
									value={fieldValue(field)}
									oninput={(event) => setField(field, event.currentTarget.value)}
								/>
								{#if fieldValue(field) !== ''}
									<IconButton
										class="absolute top-1/2 right-1.5 -translate-y-1/2"
										icon="x"
										size="sm"
										title={$translate('modals.trackMetadata.clearField')}
										disabled={saving}
										onclick={() => clearField(field)}
									/>
								{/if}
							</div>
						</label>
					{/each}
				</div>
				<label class="block space-y-1 text-sm text-text-secondary">
					<span>{$translate(`modals.trackMetadata.fields.${fieldLabels.genre}`)}</span>
					<div class="relative" bind:this={genreWrapper}>
						<input
							class="w-full rounded-md border border-stroke bg-surface-0 px-3 py-2 pr-8 text-text-primary outline-none focus:border-brand-primary"
							type="text"
							role="combobox"
							aria-autocomplete="list"
							aria-expanded={genreListVisible}
							aria-controls={genreListboxId}
							aria-activedescendant={activeGenreOptionId}
							value={fieldValue('genre')}
							onfocus={handleGenreFocus}
							oninput={(event) => handleGenreInput(event.currentTarget.value)}
							onkeydown={handleGenreKeydown}
							onblur={closeGenreSuggestions}
						/>
						{#if fieldValue('genre') !== ''}
							<IconButton
								class="absolute top-1/2 right-1.5 -translate-y-1/2"
								icon="x"
								size="sm"
								title={$translate('modals.trackMetadata.clearField')}
								disabled={saving}
								onclick={() => clearField('genre')}
							/>
						{/if}
						{#if genreListVisible}
							<div
								id={genreListboxId}
								role="listbox"
								aria-label={$translate(`modals.trackMetadata.fields.${fieldLabels.genre}`)}
								class="absolute top-full left-0 z-50 mt-1 max-h-56 w-full overflow-y-auto rounded-md border border-stroke bg-surface-2 py-1 shadow-lg"
							>
								{#each visibleGenreSuggestions as suggestion, index (suggestion)}
									<button
										type="button"
										id={`genre-suggestion-${index}`}
										role="option"
										aria-selected={highlightedGenreIndex === index}
										class="block w-full px-3 py-1.5 text-left text-sm hover:cursor-pointer {highlightedGenreIndex ===
										index
											? 'bg-surface-1 text-brand-primary'
											: 'text-text-primary hover:bg-surface-1'}"
										onmousedown={(event) => event.preventDefault()}
										onmouseenter={() => (highlightedGenreIndex = index)}
										onclick={(event) => {
											event.preventDefault()
											event.stopPropagation()
											selectGenreSuggestion(suggestion)
										}}
									>
										{suggestion}
									</button>
								{/each}
							</div>
						{/if}
					</div>
				</label>
				<div class="space-y-1 text-sm text-text-secondary">
					<span>{$translate('modals.trackMetadata.fields.rating')}</span>
					<div class="flex items-center gap-3">
						<div class="flex items-center gap-1 text-3xl leading-none">
							{#each [1, 2, 3, 4, 5] as star (star)}
								<button
									type="button"
									disabled={saving}
									aria-label={`${star}/5`}
									class={star <= currentRating ? 'text-warning' : 'text-text-tertiary/50'}
									onclick={() => handleRatingChange(star === currentRating ? 0 : star)}
								>
									★
								</button>
							{/each}
						</div>
						{#if currentRating > 0}
							<Button variant="secondary" size="sm" disabled={saving} onclick={() => handleRatingChange(0)}>
								{$translate('editor.cleanRating')}
							</Button>
						{/if}
					</div>
				</div>
			</section>

			<section class="space-y-3 border-t border-stroke pt-5">
				<h3 class="text-sm font-semibold text-text-primary">
					{$translate('modals.trackMetadata.technicalDetails')}
				</h3>
				<dl class="grid grid-cols-1 gap-x-4 gap-y-2 text-sm sm:grid-cols-2">
					{#each readOnlyProperties as item (item.key)}
						<div class="min-w-0">
							<dt class="text-text-secondary">{$translate(`modals.trackMetadata.readOnly.${item.key}`)}</dt>
							<dd class="truncate text-text-primary" title={item.value}>{item.value}</dd>
						</div>
					{/each}
				</dl>
			</section>
		</div>

		<div class="flex justify-end gap-2 border-t border-stroke-subtle px-4 py-3">
			<Button variant="secondary" disabled={saving || !hasChanges} onclick={handleSave}>
				{saving ? $translate('common.loading') : $translate('common.save')}
			</Button>
		</div>
	{/if}
</div>

<ConfirmModal
	open={pendingChange !== null}
	title={$translate('modals.confirm.discardChangesTitle')}
	message={$translate('modals.confirm.discardChangesMessage')}
	confirmLabel={$translate('common.discard')}
	cancelLabel={$translate('common.cancel')}
	destructive={true}
	onConfirm={() => {
		if (pendingChange) loadTrack(pendingChange.track)
	}}
	onCancel={() => {
		pendingChange = null
	}}
/>
