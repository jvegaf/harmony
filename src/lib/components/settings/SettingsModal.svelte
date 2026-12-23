<script lang="ts">
	import type { SettingsPage } from '$shared/types'
	import { settingsStore } from '$shared/stores/settings'
	import { diagnosticsStore } from '$lib/stores/diagnostics'
	import { Text } from '$lib/components/common'
	import Modal from '$lib/components/common/Modal.svelte'
	import Button from '$lib/components/common/Button.svelte'
	import Icon from '$lib/components/common/Icon.svelte'
	import { translate } from '$shared/i18n'
	import {
		GeneralTab,
		LibraryTab,
		AppearanceTab,
		SoundTab,
		DiagnosticsTab,
		AboutTab,
		TaggerTab,
		TraktorTab,
		DuplicateFinderTab,
		ShortcutsTab,
	} from './tabs'

	type Props = {
		open: boolean
		initialTab?: SettingsPage
		onClose: () => void
	}

	let { open, initialTab, onClose }: Props = $props()

	let contentEl: HTMLDivElement | undefined = $state()
	let activePage: SettingsPage = $state('general')

	const allTabs: { page: SettingsPage; icon: string; fill?: boolean }[] = [
		{ page: 'general', icon: 'sliders-horizontal' },
		{ page: 'appearance', icon: 'palette' },
		{ page: 'library', icon: 'library' },
		{ page: 'traktor', icon: 'download' },
		{ page: 'sound', icon: 'volume-full', fill: true },
		{ page: 'tagger', icon: 'tag' },
		{ page: 'duplicateFinder', icon: 'copy' },
		{ page: 'shortcuts', icon: 'bolt' },
		{ page: 'diagnostics', icon: 'terminal' },
		{ page: 'about', icon: 'info' },
	]

	const tabs = $derived(allTabs)

	// Set active page when opening (use initialTab if provided, otherwise default to 'general')
	$effect(() => {
		if (open) {
			activePage = initialTab ?? 'general'
		}
	})

	// Refresh audio devices when opening sound settings
	$effect(() => {
		if (open && activePage === 'sound') {
			settingsStore.refreshAudioDevices()
		}
	})

	// Load diagnostics when opening diagnostics settings
	$effect(() => {
		if (open && activePage === 'diagnostics') {
			diagnosticsStore.load()
		}
	})

	// Reset scroll position when switching tabs
	$effect(() => {
		/* eslint-disable-next-line @typescript-eslint/no-unused-expressions */
		activePage
		contentEl?.scrollTo(0, 0)
	})
</script>

<Modal {open} {onClose} size="settings" flush>
	<div class="flex h-[max(500px,calc(85vh_-_4rem))]">
		<!-- Sidebar -->
		<div class="flex w-48 flex-col border-r border-stroke bg-surface-0 p-4">
			<Text variant="header-1" class="mb-4">{$translate('settings.title')}</Text>
			<nav class="space-y-1">
				{#each tabs as tab (tab.page)}
					<button
						type="button"
						class="flex w-full items-center gap-2 rounded-md px-3 py-2
						text-sm font-medium hover:cursor-pointer {activePage === tab.page
							? 'bg-brand-muted text-brand-primary'
							: 'text-text-secondary hover:bg-surface-2 hover:text-text-primary'}"
						onclick={() => (activePage = tab.page)}
					>
						<Icon name={tab.icon} class="h-4 w-4" fill={tab.fill} />
						{$translate(`settings.tabs.${tab.page}`)}
					</button>
				{/each}
			</nav>
		</div>

		<!-- Content -->
		<div bind:this={contentEl} class="flex-1 overflow-auto p-6">
			{#if activePage === 'general'}
				<GeneralTab />
			{:else if activePage === 'appearance'}
				<AppearanceTab />
			{:else if activePage === 'library'}
				<LibraryTab />
			{:else if activePage === 'sound'}
				<SoundTab />
			{:else if activePage === 'diagnostics'}
				<DiagnosticsTab />
			{:else if activePage === 'about'}
				<AboutTab />
			{:else if activePage === 'tagger'}
				<TaggerTab />
			{:else if activePage === 'traktor'}
				<TraktorTab />
			{:else if activePage === 'duplicateFinder'}
				<DuplicateFinderTab />
			{:else if activePage === 'shortcuts'}
				<ShortcutsTab />
			{/if}
		</div>
	</div>

	{#snippet footer()}
		<Button variant="secondary" onclick={onClose}>{$translate('common.close')}</Button>
	{/snippet}
</Modal>
