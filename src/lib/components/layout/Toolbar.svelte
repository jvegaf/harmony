<script lang="ts">
	import { Button, IconButton, Tooltip } from '$lib/components/common'
	import Icon from '$lib/components/common/Icon.svelte'
	import { isDev, libraryStore } from '$lib/stores'
	import { translate } from '$shared/i18n'

	type Props = {
		duplicateFinderActive?: boolean
		onImport?: () => void
		onDuplicateFinderClick?: () => void
		onSettings?: () => void
		onDevTools?: () => void
	}

	let { duplicateFinderActive = false, onImport, onDuplicateFinderClick, onSettings, onDevTools }: Props = $props()
</script>

<div class="flex flex-1 items-center justify-end gap-2 rounded-bl-md py-4 pr-3 pl-4">
	{#if $libraryStore.musicLibraryFolder}
		<Button variant="primary" size="sm" onclick={onImport}>
			<Icon name="upload" class="mr-1.5 h-4 w-4" />
			{$translate('library.importTracks')}
		</Button>
	{/if}
	<Tooltip text={$translate('nav.duplicateFinder')} position="bottom" delay={250}>
		<button
			type="button"
			class="inline-flex h-8 w-8 items-center justify-center rounded-md transition-colors focus:ring-2 focus:ring-brand-primary focus:outline-none {duplicateFinderActive
				? 'bg-brand-muted text-brand-primary hover:cursor-pointer'
				: 'text-text-secondary hover:cursor-pointer hover:bg-surface-2 hover:text-text-primary'}"
			aria-label={$translate('nav.duplicateFinder')}
			onclick={onDuplicateFinderClick}
		>
			<Icon name="copy" class="h-5 w-5" />
		</button>
	</Tooltip>
	{#if $isDev}
		<Tooltip text={$translate('common.developerTools')} position="bottom" delay={250}>
			<IconButton icon="terminal" iconClass="h-5 w-5" onclick={onDevTools} />
		</Tooltip>
	{/if}
	<Tooltip text={$translate('settings.title')} position="bottom" delay={250}>
		<IconButton icon="settings" iconClass="h-5 w-5" onclick={onSettings} />
	</Tooltip>
</div>
