<script lang="ts">
	import type { DuplicateTrackRef } from '$shared/types'
	import { translate } from '$shared/i18n'
	import { Button, Icon, Modal, Text } from '$lib/components/common'

	type Props = {
		open: boolean
		tracks: DuplicateTrackRef[]
		deleting?: boolean
		onConfirm: () => void
		onCancel: () => void
	}

	let { open, tracks, deleting = false, onConfirm, onCancel }: Props = $props()
</script>

<Modal {open} title={$translate('duplicateFinder.confirm.title')} size="md" onClose={onCancel}>
	<div class="space-y-4">
		<Text>{$translate('duplicateFinder.confirm.message', { values: { count: tracks.length } })}</Text>

		<div>
			<Text variant="caption" as="p" class="mb-1">{$translate('duplicateFinder.confirm.filesLabel')}</Text>
			<ul class="space-y-1 rounded-md border border-stroke bg-surface-2 p-3">
				{#each tracks as track (track.trackId)}
					<li class="flex items-start gap-2">
						<Icon name="warning" class="mt-0.5 h-4 w-4 flex-shrink-0 text-warning" />
						<code class="text-xs break-all text-text-secondary">{track.filePath}</code>
					</li>
				{/each}
			</ul>
		</div>

		<div class="rounded-md border border-warning/20 bg-warning/10 p-3">
			<Text color="warning">{$translate('duplicateFinder.confirm.warning')}</Text>
		</div>
	</div>

	{#snippet footer()}
		<Button variant="ghost" onclick={onCancel}>{$translate('common.cancel')}</Button>
		<Button variant="danger" disabled={deleting || tracks.length === 0} onclick={onConfirm}>
			{$translate('duplicateFinder.confirm.delete', { values: { count: tracks.length } })}
		</Button>
	{/snippet}
</Modal>
