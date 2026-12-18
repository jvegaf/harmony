<script lang="ts">
	import type { Track } from '$shared/types'
	import { getTrackDisplayName, getTrackDisplayArtist } from '$shared/utils'
	import { AlbumArt, AlbumArtModal, Text } from '$lib/components/common'
	import { translate } from '$shared/i18n'

	type Props = {
		track: Track | null
		onLocate?: () => void
	}

	let { track, onLocate }: Props = $props()

	let showArtworkModal = $state(false)

	function handleArtworkClick() {
		if (track?.artwork_path) {
			showArtworkModal = true
		}
	}
</script>

<div class="flex min-w-0 items-center gap-3">
	<AlbumArt
		artworkPath={track?.artwork_path ?? null}
		size="md"
		onclick={handleArtworkClick}
		class={track?.artwork_path ? 'cursor-zoom-in' : ''}
	/>

	<div class="min-w-0 flex-1">
		{#if track}
			<button
				class="block max-w-full cursor-pointer truncate text-left text-sm font-medium text-text-primary hover:underline"
				onclick={() => onLocate?.()}
			>
				{getTrackDisplayName(track)}
			</button>
			<Text variant="caption" as="p" color="secondary" truncate>
				{getTrackDisplayArtist(track)}
			</Text>
		{:else}
			<Text color="tertiary">{$translate('player.noTrackSelected')}</Text>
		{/if}
	</div>
</div>

{#if showArtworkModal && track}
	<AlbumArtModal
		open={showArtworkModal}
		artworkPath={track?.artwork_path ?? null}
		trackTitle={getTrackDisplayName(track)}
		onClose={() => (showArtworkModal = false)}
	/>
{/if}
