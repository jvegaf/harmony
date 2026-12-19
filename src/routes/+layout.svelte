<script lang="ts">
	import '../style.css'
	import type { Snippet } from 'svelte'
	import type { Language, Playlist, TagCategory, Tag, TagSelectionState, UsbDevice } from '$shared/types'
	import ToastContainer from '$lib/components/common/ToastContainer.svelte'
	import CrashScreen from '$lib/components/common/CrashScreen.svelte'
	import SplashScreen from '$lib/components/common/SplashScreen.svelte'
	import { AboutDialog, OnboardingWizard } from '$lib/components/onboarding'
	import { WizardTour } from '$lib/components/wizard'
	import { onMount } from 'svelte'
	import { get } from 'svelte/store'
	import { PUBLIC_APP_VERSION } from '$env/static/public'
	import { isDev } from '$lib/stores/app'
	import { settingsStore, hasCompletedOnboarding, hasCompletedWizard } from '$shared/stores/settings'
	import {
		startListening as startImportProgressListening,
		stopListening as stopImportProgressListening,
	} from '$shared/stores/library'
	import { splashVisible } from '$lib/stores/splash'
	import { useGlobalErrorHandler, hasAudioDrag } from '$lib/hooks'
	import { initializeI18n, translate } from '$shared/i18n'
	import { Sidebar, Toolbar } from '$lib/components/layout'
	import { Player } from '$lib/components/player'
	import { ResizeHandle, Text } from '$lib/components/common'
	import {
		playlistsStore,
		tagsStore,
		uiStore,
		uiLayoutStore,
		selectedTrackIds,
		visibleDevices,
		computeTagStates,
		trackCount,
		displayedTracks,
		pageActions,
	} from '$lib/stores'
	import { duplicateFinderNavigation } from '$lib/stores/duplicateFinder'
	import { listen } from '@tauri-apps/api/event'
	import { setMenuItemEnabled, setOnboardingItemsEnabled } from '$shared/api/app'

	interface Props {
		children: Snippet
	}

	let { children }: Props = $props()
	let i18nReady = $state(false)
	let splashVersion = PUBLIC_APP_VERSION
	let onboardingComplete = $state(false)
	let showOnboarding = $derived(!$splashVisible && !$hasCompletedOnboarding && !onboardingComplete)
	let showAboutDialog = $state(false)
	let showWizardTour = $state(false)

	// =========================================================================
	// Layout State (subscribed from stores)
	// =========================================================================

	let playlists = $state<Playlist[]>([])
	let tagCategories = $state<TagCategory[]>([])
	let devices = $state<UsbDevice[]>([])
	let selectedPlaylistId = $state<string | null>(null)
	let selectedFolderId = $state<string | null>(null)
	let selectedTagIds = $state<string[]>([])
	let sidebarWidth = $state(240)
	let duplicateFinderActive = $state(false)

	// Tag toggle state
	let tagStates = $state<Map<string, TagSelectionState>>(new Map())
	let tagCounts = $state<Map<string, number>>(new Map())

	// =========================================================================
	// Store Subscriptions
	// =========================================================================

	$effect(() => {
		const unsubPlaylists = playlistsStore.subscribe((state) => {
			playlists = state.playlists
		})
		const unsubTags = tagsStore.subscribe((state) => {
			tagCategories = state.categories
		})
		const unsubUI = uiStore.subscribe((state) => {
			selectedPlaylistId = state.selectedPlaylistId
			selectedFolderId = state.selectedFolderId
			selectedTagIds = state.viewFilters[state.activeView].selectedTagIds
		})
		const unsubLayout = uiLayoutStore.subscribe((state) => {
			sidebarWidth = state.sidebarWidth
		})
		const unsubDevices = visibleDevices.subscribe((visibleDevicesList) => {
			devices = visibleDevicesList
		})
		const unsubDuplicateFinder = duplicateFinderNavigation.subscribe((active) => {
			duplicateFinderActive = active
		})

		return () => {
			unsubPlaylists()
			unsubTags()
			unsubUI()
			unsubLayout()
			unsubDevices()
			unsubDuplicateFinder()
		}
	})

	// =========================================================================
	// Effects (migrated from +page.svelte)
	// =========================================================================

	// What a sidebar tag click applies to.
	let tagTargetIds = $derived($selectedTrackIds)

	// Compute tag states when selection or tracks change
	$effect(() => {
		const result = computeTagStates(tagCategories, $displayedTracks, $selectedTrackIds)
		tagStates = result.states
		tagCounts = result.counts
	})

	// Clear recently toggled tags when selection changes
	let previousSelectedIds = $state<Set<string>>(new Set())
	$effect(() => {
		const currentIds = tagTargetIds
		if (currentIds.size !== previousSelectedIds.size || ![...currentIds].every((id) => previousSelectedIds.has(id))) {
			uiStore.clearAllRecentlyToggledTags()
			previousSelectedIds = new Set(currentIds)
		}
	})

	$effect(() => {
		setMenuItemEnabled('refresh_metadata', false)
	})

	// Disable menu items during onboarding wizard and sync state to uiStore
	$effect(() => {
		uiStore.setOnboarding(showOnboarding)
		setOnboardingItemsEnabled(!showOnboarding)
	})

	$effect(() => {
		uiStore.setWizardTourActive(showWizardTour)
	})

	// Clear tree multi-selection when navigation changes
	let prevNavPlaylistId: string | null = null
	let prevNavFolderId: string | null = null
	$effect(() => {
		const pId = selectedPlaylistId
		const fId = selectedFolderId
		if (pId !== prevNavPlaylistId || fId !== prevNavFolderId) {
			prevNavPlaylistId = pId
			prevNavFolderId = fId
			uiLayoutStore.clearSelectedTreeIds()
		}
	})

	// Prune library selection to only include visible tracks
	$effect(() => {
		const visibleIds = new Set($displayedTracks.map((t) => t.id))
		const currentSelection = $selectedTrackIds
		if (currentSelection.size === 0) return
		const pruned = new Set([...currentSelection].filter((id) => visibleIds.has(id)))
		if (pruned.size < currentSelection.size) {
			uiStore.setSelectedTracks(pruned)
		}
	})

	// Auto-start wizard tour after onboarding completes for new users
	$effect(() => {
		if (!$splashVisible && !showOnboarding && onboardingComplete && !$hasCompletedWizard) {
			setTimeout(() => {
				showWizardTour = true
			}, 600)
		}
	})

	// =========================================================================
	// Derived State
	// =========================================================================

	const contextPlaylists = $derived(playlists.filter((p) => p.context === 'library'))

	// =========================================================================
	// Handlers
	// =========================================================================

	function handleSidebarResize(delta: number) {
		uiLayoutStore.setSidebarWidth(sidebarWidth + delta)
	}

	function leaveDuplicateFinder() {
		duplicateFinderNavigation.close()
	}

	function handlePlaylistItemClick(_playlist: Playlist, newSelectedIds: Set<string>, _isModifierClick: boolean) {
		leaveDuplicateFinder()
		uiLayoutStore.setSelectedTreeIds(newSelectedIds)
	}

	function handlePlaylistContextMenu(e: MouseEvent, playlist: Playlist) {
		leaveDuplicateFinder()
		uiLayoutStore.setContextMenuPlaylistId(playlist.id)
		$pageActions?.getContextMenuOrchestrator()?.openPlaylistMenu(e, playlist, 'tree')
	}

	function handlePlaylistMultiContextMenu(e: MouseEvent, playlists: Playlist[]) {
		uiLayoutStore.clearContextMenuPlaylistId()
		$pageActions?.getContextMenuOrchestrator()?.openPlaylistMenu(e, playlists, 'tree')
	}

	function handleTagContextMenu(e: MouseEvent, tag: Tag, category: TagCategory) {
		$pageActions?.getContextMenuOrchestrator()?.openTagMenu(e, { type: 'tag', tag, category })
	}

	function handleCategoryContextMenu(e: MouseEvent, category: TagCategory) {
		$pageActions?.getContextMenuOrchestrator()?.openTagMenu(e, { type: 'category', category })
	}

	function handleDeviceContextMenu(e: MouseEvent, device: UsbDevice) {
		$pageActions?.getContextMenuOrchestrator()?.openDeviceMenu(e, device)
	}

	// =========================================================================
	// Initialization
	// =========================================================================

	onMount(() => {
		async function init() {
			// S4: fall back to the pre-rename 'crate-language' key when 'harmony-language'
			// is missing, then the store persists the new key (see settings.ts).
			const cachedLanguage = (localStorage.getItem('harmony-language') ??
				localStorage.getItem('crate-language')) as Language | null
			await initializeI18n(cachedLanguage)
			i18nReady = true
			await settingsStore.load()
			await startImportProgressListening()
		}
		init()

		const cleanupErrorHandler = useGlobalErrorHandler()

		const dragoverHandler = (e: DragEvent) => {
			if (hasAudioDrag) {
				e.preventDefault()
			}
			e.stopPropagation()
		}

		const dropHandler = (e: DragEvent) => {
			e.preventDefault()
			e.stopPropagation()
		}

		window.addEventListener('dragover', dragoverHandler)
		window.addEventListener('drop', dropHandler)

		const contextMenuHandler = (e: MouseEvent) => {
			if (!get(isDev)) {
				e.preventDefault()
			}
		}
		document.addEventListener('contextmenu', contextMenuHandler)

		// Listen for menu actions handled at the layout level
		let unlistenMenuAction: (() => void) | null = null
		listen<string>('menu-action', (event) => {
			if (event.payload === 'about' && showOnboarding) {
				showAboutDialog = true
			}
			if (event.payload === 'feature_tour' && !showOnboarding) {
				showWizardTour = true
			}
		}).then((unlisten) => {
			unlistenMenuAction = unlisten
		})

		return () => {
			cleanupErrorHandler()
			stopImportProgressListening()
			unlistenMenuAction?.()
			window.removeEventListener('dragover', dragoverHandler)
			window.removeEventListener('drop', dropHandler)
			document.removeEventListener('contextmenu', contextMenuHandler)
		}
	})
</script>

<SplashScreen show={$splashVisible} version={splashVersion} />

{#if showOnboarding}
	<OnboardingWizard
		onComplete={() => {
			onboardingComplete = true
			settingsStore.completeOnboarding()
		}}
	/>
	<AboutDialog open={showAboutDialog} onClose={() => (showAboutDialog = false)} />
{/if}

<div class="flex h-screen w-screen flex-col overflow-hidden bg-surface-0 text-text-primary">
	{#if i18nReady}
		<div
			class="flex h-full flex-col transition-opacity duration-300"
			style="opacity: {$splashVisible || showOnboarding ? 0 : 1}; pointer-events: {$splashVisible || showOnboarding
				? 'none'
				: 'auto'}"
		>
			<!-- Unified Header: Logo + Toolbar -->
			<div class="relative flex rounded-br bg-surface-1">
				<div class="flex flex-shrink-0 items-center justify-center gap-2" style="width: {sidebarWidth}px">
					<div
						class="h-6 w-6 bg-brand-primary"
						style="-webkit-mask-image: url('/harmony-logo.svg'); -webkit-mask-size: contain; -webkit-mask-repeat: no-repeat; -webkit-mask-position: center; mask-image: url('/harmony-logo.svg'); mask-size: contain; mask-repeat: no-repeat; mask-position: center;"
					></div>
					<Text variant="header-1" as="span" weight="bold">Harmony</Text>
					{#if $isDev}
						<span class="rounded bg-amber-500/20 px-1.5 py-0.5 text-xs font-medium text-amber-500">DEV</span>
					{/if}
				</div>

				<Toolbar
					onImport={() => $pageActions?.trackController.handleImport()}
					onSettings={() => $pageActions?.getModalOrchestrator()?.openSettingsModal()}
					onDevTools={() => $pageActions?.handleToggleDevTools()}
				/>
			</div>

			<div class="relative flex flex-1 overflow-hidden bg-surface-1">
				<!-- Left: Sidebar -->
				<div class="flex-shrink-0" style="width: {sidebarWidth}px">
					<Sidebar
						playlists={contextPlaylists}
						{tagCategories}
						{devices}
						{selectedPlaylistId}
						{selectedFolderId}
						contextMenuPlaylistId={$uiLayoutStore.contextMenuPlaylistId}
						{selectedTagIds}
						selectedTrackIds={tagTargetIds}
						selectedTreeIds={$uiLayoutStore.selectedTreeIds}
						{tagStates}
						{tagCounts}
						trackCount={$trackCount}
						showHeader={false}
						{duplicateFinderActive}
						onDuplicateFinderClick={() => duplicateFinderNavigation.open()}
						onLibraryClick={() => {
							leaveDuplicateFinder()
							uiLayoutStore.clearSelectedTreeIds()
							$pageActions?.playlistController.handleLibraryClick()
						}}
						onPlaylistSelect={(p) => {
							leaveDuplicateFinder()
							$pageActions?.playlistController.handlePlaylistSelect(p)
						}}
						onPlaylistItemClick={handlePlaylistItemClick}
						onPlaylistContextMenu={handlePlaylistContextMenu}
						onPlaylistMultiContextMenu={handlePlaylistMultiContextMenu}
						onPlaylistTreeContextMenu={(e) => $pageActions?.getContextMenuOrchestrator()?.openPlaylistTreeMenu(e)}
						onDeviceContextMenu={handleDeviceContextMenu}
						onCancelExport={() => $pageActions?.exportController.handleExportCancel()}
						onTagSelect={(tagId) => {
							leaveDuplicateFinder()
							$pageActions?.tagController.selectTag(tagId)
						}}
						onTagToggle={(tagId, state) => $pageActions?.tagController.toggleTagOnTracks(tagId, state)}
						onTagContextMenu={handleTagContextMenu}
						onCategoryContextMenu={handleCategoryContextMenu}
						onOpenPlaylistCreateMenu={(trigger) =>
							$pageActions?.getContextMenuOrchestrator()?.togglePlaylistCreateMenu(trigger)}
						onCreateCategory={() => $pageActions?.getModalOrchestrator()?.openCreateCategoryModal()}
						onCreateTag={(categoryId) => $pageActions?.getModalOrchestrator()?.openCreateTagModal(categoryId)}
						onTagsWhitespaceContextMenu={(e) => $pageActions?.getContextMenuOrchestrator()?.openTagsSidebarMenu(e)}
						onTracksDrop={(playlistId, trackIds) =>
							$pageActions?.trackController.handleTracksDropOnPlaylist(playlistId, trackIds)}
						onPlaylistMove={(playlistId, targetFolderId) =>
							$pageActions?.playlistController.handlePlaylistDragMove(playlistId, targetFolderId)}
					/>
				</div>

				<ResizeHandle onResize={handleSidebarResize} />

				<!-- Right: Main Content -->
				<div class="flex flex-1 overflow-hidden rounded-tl-md border-t border-l border-stroke">
					{@render children()}
				</div>
			</div>

			<Player
				onNext={() => $pageActions?.playNextTrack()}
				onPrevious={() => $pageActions?.playPreviousTrack()}
				onLocateTrack={() => $pageActions?.locatePlayingTrack()}
			/>
		</div>
	{/if}
</div>

{#if showWizardTour}
	<WizardTour
		onComplete={() => {
			showWizardTour = false
			settingsStore.completeWizard()
		}}
		onSkip={() => {
			showWizardTour = false
			settingsStore.completeWizard()
		}}
	/>
{/if}

<ToastContainer />
<CrashScreen />
