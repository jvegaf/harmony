<script lang="ts">
	import type { Track } from '$shared/types'
	import { translate } from '$shared/i18n'
	import Button from '$lib/components/common/Button.svelte'
	import Modal from '$lib/components/common/Modal.svelte'
	import Text from '$lib/components/common/Text.svelte'

	type Props = {
		open: boolean
		tracks: Track[]
		onClose: () => void
		onFindTags: () => void
	}

	let { open, tracks, onClose, onFindTags }: Props = $props()

	function fileName(filePath: string): string {
		const segments = filePath.split(/[\\/]/)
		return segments[segments.length - 1] ?? filePath
	}
</script>

<Modal {open} title={$translate('modals.importMetadata.title')} size="lg" onClose={onClose}>
	<div class="space-y-4">
		<Text variant="caption" as="p">{$translate('modals.importMetadata.description')}</Text>
		<Text variant="body-2" as="p" weight="medium">
			{$translate('modals.importMetadata.count', { values: { count: tracks.length } })}
		</Text>

		<ul class="max-h-72 space-y-2 overflow-y-auto">
			{#each tracks as track (track.id)}
				<li class="rounded-md border border-stroke bg-surface-0 px-3 py-2">
					<Text variant="body-2" truncate>{track.title || $translate('common.untitled')}</Text>
					<Text variant="caption" color="secondary" truncate>
						{track.artist || $translate('common.unknownArtist')}
					</Text>
					<Text variant="caption" color="tertiary" truncate title={track.file_path}>
						{fileName(track.file_path)}
					</Text>
				</li>
			{/each}
		</ul>
	</div>

	{#snippet footer()}
		<Button variant="ghost" onclick={onClose}>{$translate('common.close')}</Button>
		<Button variant="primary" onclick={onFindTags}>{$translate('modals.importMetadata.findTags')}</Button>
	{/snippet}
</Modal>
