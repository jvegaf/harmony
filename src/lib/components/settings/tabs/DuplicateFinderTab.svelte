<script lang="ts">
	import { Checkbox, Text } from '$lib/components/common'
	import {
		duplicateDurationEnabled,
		duplicateDurationToleranceSecs,
		duplicateSimilarityThreshold,
		settingsStore,
	} from '$shared/stores/settings'
	import { translate } from '$shared/i18n'

	function handleDurationEnabledChange(checked: boolean) {
		settingsStore.setDuplicateDurationEnabled(checked)
	}

	function handleToleranceChange(event: Event) {
		const seconds = Number((event.target as HTMLInputElement).value)
		settingsStore.setDuplicateDurationTolerance(seconds)
	}

	function handleThresholdChange(event: Event) {
		const percent = Number((event.target as HTMLInputElement).value)
		settingsStore.setDuplicateSimilarityThreshold(percent)
	}
</script>

<div class="space-y-8">
	<section>
		<Text variant="header-3" class="mb-2">{$translate('settings.duplicateFinder.criteria')}</Text>
		<Text variant="caption" as="p" class="mb-4">{$translate('settings.duplicateFinder.description')}</Text>

		<div class="space-y-4">
			<div class="flex items-center justify-between">
				<Text variant="body-1">{$translate('settings.duplicateFinder.similarityThreshold')}</Text>
				<Text variant="body-1" class="font-mono text-text-secondary">
					{$duplicateSimilarityThreshold}%
				</Text>
			</div>
			<input
				type="range"
				min="50"
				max="100"
				step="1"
				value={$duplicateSimilarityThreshold}
				oninput={handleThresholdChange}
				class="accent-brand-primary w-full max-w-md"
			/>
			<Text variant="caption" as="p">
				{$translate('settings.duplicateFinder.similarityThresholdDescription')}
			</Text>

			<div>
				<Checkbox
					checked={$duplicateDurationEnabled}
					onchange={handleDurationEnabledChange}
					label={$translate('settings.duplicateFinder.durationEnabled')}
				/>
				<Text variant="caption" as="p" class="ml-6">
					{$translate('settings.duplicateFinder.durationEnabledDescription')}
				</Text>
			</div>

			{#if $duplicateDurationEnabled}
				<div class="ml-6 space-y-2">
					<div class="flex items-center justify-between">
						<Text variant="body-1">{$translate('settings.duplicateFinder.durationTolerance')}</Text>
						<Text variant="body-1" class="font-mono text-text-secondary">
							{$duplicateDurationToleranceSecs}s
						</Text>
					</div>
					<input
						type="range"
						min="1"
						max="10"
						step="1"
						value={$duplicateDurationToleranceSecs}
						oninput={handleToleranceChange}
						class="accent-brand-primary w-full max-w-md"
					/>
					<Text variant="caption" as="p">
						{$translate('settings.duplicateFinder.durationToleranceDescription')}
					</Text>
				</div>
			{/if}
		</div>
	</section>
</div>
