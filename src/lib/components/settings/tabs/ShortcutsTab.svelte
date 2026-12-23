<script lang="ts">
	import { onDestroy } from 'svelte'
	import { get } from 'svelte/store'
	import type { ShortcutBinding } from '$shared/types'
	import {
		bindingFromKeyEvent,
		defaultShortcutBindings,
		formatShortcutBinding,
		parseShortcutBinding,
		settingsStore,
		shortcuts,
		shortcutCaptureActive,
		validateShortcutBindings,
	} from '$shared/stores/settings'
	import { translate } from '$shared/i18n'
	import { Icon, Text } from '$lib/components/common'

	const defaults = defaultShortcutBindings()

	function defaultFor(action: string): string {
		return defaults.find((binding) => binding.action === action)?.binding ?? ''
	}

	function actionLabel(action: string): string {
		return $translate(`settings.shortcuts.actions.${action}`)
	}

	let drafts = $state<ShortcutBinding[]>([])
	let syncedBindings: ShortcutBinding[] | null = null
	let recordingAction = $state<string | null>(null)
	let captureError = $state<string | null>(null)
	let saveError = $state<string | null>(null)

	const MODIFIER_KEYS = new Set(['Shift', 'Control', 'Alt', 'Meta', 'Command', 'Cmd', 'Option'])

	function stopRecording() {
		recordingAction = null
		captureError = null
		shortcutCaptureActive.set(false)
	}

	onDestroy(stopRecording)

	// Keep local drafts in sync with persisted store changes while preserving invalid drafts.
	$effect(() => {
		const persisted = $shortcuts
		if (persisted === syncedBindings) return
		syncedBindings = persisted
		stopRecording()
		saveError = null
		drafts = persisted.map((binding) => ({ ...binding }))
	})

	function errorFor(action: string): string | null {
		const entry = drafts.find((binding) => binding.action === action)
		if (!entry) return null
		const parsed = parseShortcutBinding(entry.binding)
		if (!parsed) return $translate('settings.shortcuts.invalid')
		const combination = formatShortcutBinding(parsed)
		const conflict = drafts.find((other) => {
			if (other.action === action) return false
			const otherParsed = parseShortcutBinding(other.binding)
			return otherParsed !== null && formatShortcutBinding(otherParsed) === combination
		})
		if (conflict) {
			return $translate('settings.shortcuts.conflict', { values: { action: actionLabel(conflict.action) } })
		}
		return null
	}

	let rowErrors = $derived(new Map(drafts.map((entry) => [entry.action, errorFor(entry.action)])))
	let validationMessage = $derived(saveError ?? Array.from(rowErrors.values()).find((error) => error !== null) ?? null)

	async function commit(next: ShortcutBinding[]) {
		saveError = null
		if (validateShortcutBindings(next)) return
		const ok = await settingsStore.setShortcuts(next)
		if (!ok) {
			drafts = get(shortcuts).map((binding) => ({ ...binding }))
			saveError = $translate('settings.shortcuts.saveFailed')
		}
	}

	function handleCaptureKeydown(event: KeyboardEvent) {
		if (recordingAction === null) return
		event.preventDefault()
		event.stopPropagation()
		const candidate = bindingFromKeyEvent(event)
		if (!candidate) {
			if (!MODIFIER_KEYS.has(event.key)) {
				captureError = $translate('settings.shortcuts.invalidCapture')
			}
			return
		}
		captureError = null
		const next = drafts.map((binding) =>
			binding.action === recordingAction ? { ...binding, binding: candidate } : binding
		)
		drafts = next
		stopRecording()
		void commit(next)
	}

	function toggleRecording(action: string) {
		if (recordingAction === action) {
			stopRecording()
			return
		}
		recordingAction = action
		captureError = null
		saveError = null
		shortcutCaptureActive.set(true)
	}

	function handleReset(action: string) {
		stopRecording()
		saveError = null
		void commit(
			drafts.map((binding) => (binding.action === action ? { ...binding, binding: defaultFor(action) } : binding))
		)
	}

	function handleResetAll() {
		stopRecording()
		saveError = null
		void commit(defaults.map((binding) => ({ ...binding })))
	}
</script>

<svelte:window onkeydown={handleCaptureKeydown} />

<div class="space-y-6">
	<section>
		<Text variant="header-3" class="mb-2">{$translate('settings.shortcuts.title')}</Text>
		<Text variant="caption" as="p" class="mb-4">{$translate('settings.shortcuts.description')}</Text>

		{#if validationMessage}
			<div
				data-testid="shortcut-validation-error"
				role="alert"
				class="mb-4 rounded-md border border-danger/40 bg-danger/10 px-3 py-2"
			>
				<Text variant="caption" as="p" color="danger">{validationMessage}</Text>
			</div>
		{/if}

		<div class="mb-4 flex justify-end">
			<button
				type="button"
				data-testid="shortcut-reset-all"
				onclick={handleResetAll}
				class="inline-flex items-center gap-1.5 rounded-md bg-surface-2 px-2.5 py-1.5 text-xs font-medium text-text-primary transition-colors hover:cursor-pointer hover:brightness-95"
			>
				<Icon name="reset" class="h-3.5 w-3.5" />
				{$translate('settings.shortcuts.resetAll')}
			</button>
		</div>

		<div class="max-w-3xl space-y-2">
			{#each drafts as entry (entry.action)}
				{@const label = actionLabel(entry.action)}
				{@const error = rowErrors.get(entry.action) ?? null}
				{@const isRecording = recordingAction === entry.action}
				{@const isDefault = entry.binding === defaultFor(entry.action)}
				{@const rowMessage = isRecording && captureError ? captureError : error}
				<div
					data-testid="shortcut-row"
					data-action={entry.action}
					class="rounded-md border border-stroke bg-surface-1 p-3"
				>
					<div class="flex items-center justify-between gap-3">
						<div data-testid="shortcut-label">
							<Text variant="body-1">{label}</Text>
						</div>
						<div class="flex shrink-0 items-center gap-2">
							<button
								type="button"
								data-testid="shortcut-capture"
								aria-label={isRecording
									? $translate('settings.shortcuts.recording')
									: $translate('settings.shortcuts.capture', { values: { action: label } })}
								onclick={() => toggleRecording(entry.action)}
								class="min-w-28 rounded-md border px-3 py-1.5 text-sm font-medium transition-colors hover:cursor-pointer {isRecording
									? 'border-brand-primary bg-brand-muted text-brand-primary'
									: 'border-stroke bg-surface-2 text-text-primary hover:brightness-95'}"
							>
								<span data-testid="shortcut-binding">{entry.binding}</span>
							</button>
							<button
								type="button"
								data-testid="shortcut-reset"
								aria-label={$translate('settings.shortcuts.reset', { values: { action: label } })}
								title={$translate('settings.shortcuts.reset', { values: { action: label } })}
								disabled={isDefault}
								onclick={() => handleReset(entry.action)}
								class="inline-flex h-8 w-8 items-center justify-center rounded-md text-text-secondary transition-colors hover:cursor-pointer hover:bg-surface-2 hover:text-text-primary disabled:cursor-not-allowed disabled:opacity-50"
							>
								<Icon name="reset" class="h-4 w-4" />
							</button>
						</div>
					</div>
					{#if rowMessage}
						<div class="mt-2" role="alert" data-testid="shortcut-error">
							<Text variant="caption" as="p" color="danger">{rowMessage}</Text>
						</div>
					{/if}
				</div>
			{/each}
		</div>
	</section>
</div>
