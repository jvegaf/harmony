<script lang="ts">
	import type { Language, DateFormat, BackupFrequency, BackupStatus } from '$shared/types'
	import { Button, Select, Text } from '$lib/components/common'
	import ConfirmModal from '$lib/components/common/ConfirmModal.svelte'
	import {
		settingsStore,
		language,
		dateFormat,
		lastBackupAt,
		backupFrequency,
		lastBackupType,
	} from '$shared/stores/settings'
	import { backupStore, isBackupBusy, backupProgress } from '$lib/stores/backup'
	import { toastStore } from '$shared/stores/toast'
	import { SUPPORTED_LANGUAGES, translate } from '$shared/i18n'
	import { save, open } from '@tauri-apps/plugin-dialog'
	import { withNativeDialog } from '$shared/utils'
	import * as backupApi from '$shared/api/backup'
	import type { BackupInfo } from '$shared/api/backup'
	import { get } from 'svelte/store'
	import { fade, slide } from 'svelte/transition'

	const languageOptions = SUPPORTED_LANGUAGES.map((lang) => ({
		value: lang.value,
		label: lang.nativeLabel,
		sublabel: lang.label,
	}))

	let dateFormatOptions = $derived([
		{ value: 'locale', label: $translate('settings.general.dateFormatLocale') },
		{ value: 'iso', label: $translate('settings.general.dateFormatIso') },
		{ value: 'us', label: $translate('settings.general.dateFormatUs') },
		{ value: 'eu', label: $translate('settings.general.dateFormatEu') },
		{ value: 'dot', label: $translate('settings.general.dateFormatDot') },
	])

	let backupFrequencyOptions = $derived([
		{ value: 'daily', label: $translate('settings.general.backup.frequencyDaily') },
		{ value: 'weekly', label: $translate('settings.general.backup.frequencyWeekly') },
		{ value: 'monthly', label: $translate('settings.general.backup.frequencyMonthly') },
		{ value: 'never', label: $translate('settings.general.backup.frequencyNever') },
	])

	let showRestoreConfirm = $state(false)
	let pendingRestorePath = $state<string | null>(null)
	let pendingBackupInfo = $state<BackupInfo | null>(null)

	function handleLanguageChange(value: string) {
		settingsStore.setLanguage(value as Language)
	}

	function handleDateFormatChange(value: string) {
		settingsStore.setDateFormat(value as DateFormat)
	}

	function handleBackupFrequencyChange(value: string) {
		settingsStore.setBackupFrequency(value as BackupFrequency)
	}

	function formatLastBackupDate(isoDate: string): string {
		try {
			const date = new Date(isoDate)
			return date.toLocaleDateString($language, {
				year: 'numeric',
				month: 'short',
				day: 'numeric',
				hour: 'numeric',
				minute: '2-digit',
			})
		} catch {
			return isoDate
		}
	}

	function getDefaultFilename(): string {
		const now = new Date()
		const year = now.getFullYear()
		const month = String(now.getMonth() + 1).padStart(2, '0')
		const day = String(now.getDate()).padStart(2, '0')
		return `harmony-backup-${year}-${month}-${day}`
	}

	async function handleCreateBackup() {
		const path = await withNativeDialog(() =>
			save({
				defaultPath: `${getDefaultFilename()}.harmonybackup`,
				filters: [{ name: 'Harmony Backup', extensions: ['harmonybackup'] }],
			})
		)
		if (!path) return

		backupStore.startBackup()
		try {
			await backupApi.createBackup(path)
			await settingsStore.load()
		} catch (error) {
			const message = error instanceof Error ? error.message : String(error)
			backupStore.fail(message)
			toastStore.error(message)
		}
	}

	async function handleRestoreFromBackup() {
		const path = await withNativeDialog(() =>
			open({
				// S4: the restore picker still accepts pre-rename `.cratebackup` files.
				filters: [{ name: 'Harmony Backup', extensions: ['harmonybackup', 'cratebackup'] }],
				multiple: false,
			})
		)
		if (!path) return

		pendingRestorePath = path as string

		try {
			pendingBackupInfo = await backupApi.getBackupInfo(pendingRestorePath)
		} catch {
			pendingBackupInfo = null
		}

		showRestoreConfirm = true
	}

	async function confirmRestore() {
		showRestoreConfirm = false
		const path = pendingRestorePath
		pendingRestorePath = null
		if (!path) return

		backupStore.startRestore()
		try {
			await backupApi.restoreFromBackup(path)
			// Full reload — all library data was replaced, so every store and
			// its derived/cached state needs a clean slate.
			window.location.reload()
		} catch (error) {
			const message = error instanceof Error ? error.message : String(error)
			backupStore.fail(message)
			toastStore.error(message)
		}
	}

	function cancelRestore() {
		showRestoreConfirm = false
		pendingRestorePath = null
		pendingBackupInfo = null
	}

	function getProgressLabel(status: string): string {
		const t = get(translate)
		switch (status) {
			case 'reading_data':
				return t('settings.general.backup.readingData')
			case 'collecting_artwork':
				return t('settings.general.backup.collectingArtwork')
			case 'writing_file':
				return t('settings.general.backup.writingFile')
			case 'restoring_data':
				return t('settings.general.backup.restoringData')
			case 'restoring_artwork':
				return t('settings.general.backup.restoringArtwork')
			case 'completed':
				return t('settings.general.backup.backupComplete')
			default:
				return ''
		}
	}

	function getProgressPercent(status: BackupStatus): number {
		switch (status) {
			case 'pending':
				return 5
			case 'reading_data':
				return 20
			case 'collecting_artwork':
				return 40
			case 'writing_file':
			case 'restoring_data':
				return 60
			case 'restoring_artwork':
				return 80
			case 'completed':
				return 100
		}
	}

	let restoreMessage = $derived.by(() => {
		const warning = $translate('settings.general.backup.restoreWarning')
		if (!pendingBackupInfo) return warning
		const info = pendingBackupInfo
		const contents = $translate('settings.general.backup.backupContents', {
			values: {
				tracks: info.counts.tracks,
				playlists: info.counts.playlists,
				tags: info.counts.tags,
				date: formatLastBackupDate(info.created_at),
			},
		})
		return contents
	})

	$effect(() => {
		backupStore.startListening()
		return () => backupStore.stopListening()
	})
</script>

<div class="space-y-8">
	<!-- Language Section -->
	<section>
		<Text variant="header-3" class="mb-2">{$translate('settings.general.language')}</Text>
		<Text variant="caption" as="p" class="mb-2">{$translate('settings.general.languageDescription')}</Text>
		<div class="max-w-md">
			<Select
				value={$language}
				options={languageOptions}
				placeholder={$translate('settings.general.language')}
				onchange={handleLanguageChange}
			/>
		</div>
	</section>

	<!-- Date Format Section -->
	<section>
		<Text variant="header-3" class="mb-2">{$translate('settings.general.dateFormat')}</Text>
		<Text variant="caption" as="p" class="mb-2">{$translate('settings.general.dateFormatDescription')}</Text>
		<div class="max-w-md">
			<Select
				value={$dateFormat}
				options={dateFormatOptions}
				placeholder={$translate('settings.general.dateFormat')}
				onchange={handleDateFormatChange}
			/>
		</div>
	</section>

	<!-- Backup & Restore Section -->
	<section>
		<Text variant="header-3" class="mb-2">{$translate('settings.general.backup.title')}</Text>
		<Text variant="caption" as="p" class="mb-4">{$translate('settings.general.backup.description')}</Text>

		<Text variant="caption" as="p" class="mb-2">{$translate('settings.general.backup.autoBackupFrequency')}</Text>
		<div class="mb-4 max-w-md">
			<Select value={$backupFrequency} options={backupFrequencyOptions} onchange={handleBackupFrequencyChange} />
		</div>

		{#if $lastBackupAt}
			<Text variant="caption" as="p" class="text-fg-secondary mb-4">
				{$translate('settings.general.backup.lastBackupAt', { values: { date: formatLastBackupDate($lastBackupAt) } })}
				{#if $lastBackupType === 'automatic'}
					{$translate('settings.general.backup.backupTypeAutomatic')}
				{:else if $lastBackupType === 'manual'}
					{$translate('settings.general.backup.backupTypeManual')}
				{/if}
			</Text>
		{:else}
			<Text variant="caption" as="p" class="text-fg-secondary mb-4">
				{$translate('settings.general.backup.noBackups')}
			</Text>
		{/if}

		{#if $backupProgress && $isBackupBusy}
			<div class="mb-4 max-w-md" transition:slide={{ duration: 200 }}>
				<div transition:fade={{ duration: 150 }}>
					<Text variant="caption" as="p" class="mb-2">{getProgressLabel($backupProgress.status)}</Text>
					<div class="h-1.5 w-full overflow-hidden rounded-full bg-surface-2">
						<div
							class="h-full rounded-full bg-brand-primary transition-[width] ease-out"
							style="width: {getProgressPercent($backupProgress.status)}%; transition-duration: 300ms"
						></div>
					</div>
				</div>
			</div>
		{/if}

		<div class="flex items-start gap-6">
			<div class="flex-1">
				<Text variant="caption" as="p" class="mb-2"
					>{$translate('settings.general.backup.createBackupDescription')}</Text
				>
				<Button variant="secondary" size="sm" onclick={handleCreateBackup} disabled={$isBackupBusy}>
					{$isBackupBusy
						? $translate('settings.general.backup.creatingBackup')
						: $translate('settings.general.backup.createBackup')}
				</Button>
			</div>
			<div class="flex-1">
				<Text variant="caption" as="p" class="mb-2"
					>{$translate('settings.general.backup.restoreFromBackupDescription')}</Text
				>
				<Button variant="secondary" size="sm" onclick={handleRestoreFromBackup} disabled={$isBackupBusy}>
					{$isBackupBusy
						? $translate('settings.general.backup.restoringBackup')
						: $translate('settings.general.backup.restoreFromBackup')}
				</Button>
			</div>
		</div>
	</section>
</div>

<ConfirmModal
	open={showRestoreConfirm}
	title={$translate('settings.general.backup.restoreFromBackup')}
	message={restoreMessage}
	warnings={[$translate('settings.general.backup.restoreWarning')]}
	confirmLabel={$translate('settings.general.backup.restoreFromBackup')}
	destructive={true}
	onConfirm={confirmRestore}
	onCancel={cancelRestore}
/>
