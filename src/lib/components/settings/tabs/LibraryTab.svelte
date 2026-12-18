<script lang="ts">
	import type { KeyNotationFormat, ExportFormat, UsbDevice, LibraryFolderScanResult, Track } from '$shared/types'
	import { Text, Checkbox, Button, Spinner } from '$lib/components/common'
	import DeviceItem from '$lib/components/devices/DeviceItem.svelte'
	import {
		settingsStore,
		keyNotationFormat,
		exportFormat,
		autoAnalyzeOnImport,
		autoSyncOnConnect,
		autoSyncOnChange,
		ignoredDeviceIds,
	} from '$shared/stores/settings'
	import { devices } from '$lib/stores/devices'
	import { libraryStore, tracksMissingGenre } from '$lib/stores/library'
	import { pageActions } from '$lib/stores'
	import { recalculateAllKeys } from '$shared/api/analysis'
	import { toastStore } from '$shared/stores/toast'
	import { translate } from '$shared/i18n'
	import { get } from 'svelte/store'
	// Dialog confirm rendered natively — avoids Tauri dialog-plugin confirm ACL issue.

	const musicFolderPath = $derived($libraryStore.musicLibraryFolder)
	let busy = $state(false)
	let scanning = $state(false)
	let scanResult = $state<LibraryFolderScanResult | null>(null)
	let folderError = $state<string | null>(null)
	let scanError = $state<string | null>(null)
	let convertingKeys = $state(false)
	let convertedKeyCount = $state(0)

	// Confirmation dialog state for bulk key conversion
	let showRecalcConfirm = $state(false)

	function toErrorMessage(error: unknown): string {
		return error instanceof Error ? error.message : String(error)
	}

	function handleImportedTracks(imported: Track[]) {
		if ($settingsStore.libraryOrganization !== 'genre') return
		const missing = tracksMissingGenre(imported)
		if (missing.length === 0) return
		get(pageActions)?.getModalOrchestrator()?.openImportMetadataModal(missing)
	}

	async function runScan() {
		scanResult = null
		scanError = null
		scanning = true
		try {
			scanResult = await libraryStore.scanMusicLibraryFolder({ onImportedTracks: handleImportedTracks })
		} catch (error) {
			scanError = toErrorMessage(error)
		} finally {
			scanning = false
		}
	}

	async function handleChooseFolder() {
		if (busy) return
		busy = true
		folderError = null
		try {
			const result = await libraryStore.chooseMusicLibraryFolder({
				onScanStart: () => {
					scanResult = null
					scanError = null
					scanning = true
				},
				onImportedTracks: handleImportedTracks,
			})
			if (result.status === 'selected') {
				scanResult = result.scanResult
			} else if (result.status === 'error') {
				if (result.stage === 'set') folderError = result.error
				else scanError = result.error
			}
		} finally {
			scanning = false
			busy = false
		}
	}

	async function handleRescan() {
		if (busy || !musicFolderPath) return
		busy = true
		try {
			await runScan()
		} finally {
			busy = false
		}
	}

	function handleKeyNotationFormatChange(format: KeyNotationFormat) {
		settingsStore.setKeyNotationFormat(format)
	}

	async function handleRecalculateKeys() {
		if (convertingKeys) return
		showRecalcConfirm = true
	}

	async function handleRecalcConfirmSubmit() {
		showRecalcConfirm = false
		convertingKeys = true
		convertedKeyCount = 0
		try {
			convertedKeyCount = await recalculateAllKeys(get(keyNotationFormat))
			toastStore.success($translate('settings.library.recalcComplete', { values: { count: convertedKeyCount } }))
		} catch (error) {
			console.error('Failed to recalculate track keys:', error)
			toastStore.error($translate('settings.library.recalcError'))
		} finally {
			convertingKeys = false
		}
	}

	function handleExportFormatChange(format: ExportFormat) {
		settingsStore.setExportFormat(format)
	}

	function handleAutoAnalyzeOnImportChange(checked: boolean) {
		settingsStore.setAutoAnalyzeOnImport(checked)
	}

	function handleAutoSyncOnConnectChange(checked: boolean) {
		settingsStore.setAutoSyncOnConnect(checked)
	}

	function handleAutoSyncOnChangeChange(checked: boolean) {
		settingsStore.setAutoSyncOnChange(checked)
	}

	function handleUnignoreDevice(deviceId: string) {
		settingsStore.unignoreDevice(deviceId)
	}

	// Create a minimal UsbDevice object for disconnected ignored devices
	function createMinimalDevice(id: string): UsbDevice {
		return {
			id,
			name: id,
			mount_point: '',
			volume_uuid: null,
			total_space_bytes: 0,
			available_space_bytes: 0,
			is_removable: true,
			file_system: '',
			disk_kind: '',
		}
	}

	// Map ignored device IDs to device info with full device data when connected
	const ignoredDevicesWithInfo = $derived(
		$ignoredDeviceIds.map((id) => {
			const connectedDevice = $devices.find((d) => d.id === id)
			return {
				id,
				device: connectedDevice ?? createMinimalDevice(id),
				isConnected: !!connectedDevice,
			}
		})
	)
</script>

<div class="space-y-8">
	<!-- Music Folder Section -->
	<section>
		<Text variant="header-3" class="mb-2">{$translate('settings.library.musicFolder')}</Text>
		<Text variant="caption" as="p" class="mb-4">{$translate('settings.library.musicFolderDescription')}</Text>

		<div class="flex items-center justify-between gap-4 rounded-lg border border-stroke bg-surface-1 px-4 py-3">
			<div class="min-w-0 flex-1">
				{#if musicFolderPath}
					<Text variant="caption" as="p" truncate title={musicFolderPath}>{musicFolderPath}</Text>
				{:else}
					<Text variant="caption" as="p" class="text-text-tertiary">
						{$translate('settings.library.musicFolderNotSet')}
					</Text>
				{/if}
			</div>
			<div class="flex flex-shrink-0 items-center gap-2">
				<Button
					variant="secondary"
					size="sm"
					onclick={handleChooseFolder}
					disabled={busy || $libraryStore.choosingMusicFolder}
				>
					{$translate(musicFolderPath ? 'settings.library.musicFolderChange' : 'settings.library.musicFolderChoose')}
				</Button>
				<Button variant="secondary" size="sm" onclick={handleRescan} disabled={busy || !musicFolderPath}>
					{scanning
						? $translate('settings.library.musicFolderScanning')
						: $translate('settings.library.musicFolderRescan')}
				</Button>
			</div>
		</div>

		{#if folderError}
			<Text variant="caption" as="p" color="danger" class="mt-2">
				{$translate('settings.library.musicFolderSetError', { values: { error: folderError } })}
			</Text>
		{/if}

		{#if scanError}
			<Text variant="caption" as="p" color="danger" class="mt-2">
				{$translate('settings.library.musicFolderScanError', { values: { error: scanError } })}
			</Text>
		{/if}

		{#if scanResult}
			<div class="mt-3 grid grid-cols-2 gap-x-6 gap-y-2 sm:grid-cols-4">
				<div>
					<Text variant="caption" as="p">{$translate('settings.library.musicFolderFound')}</Text>
					<Text variant="body-2" as="p" tabular>{scanResult.scanned_count}</Text>
				</div>
				<div>
					<Text variant="caption" as="p">{$translate('settings.library.musicFolderImported')}</Text>
					<Text variant="body-2" as="p" tabular>{scanResult.imported_count}</Text>
				</div>
				<div>
					<Text variant="caption" as="p">{$translate('settings.library.musicFolderSkipped')}</Text>
					<Text variant="body-2" as="p" tabular>{scanResult.skipped_existing_count}</Text>
				</div>
				<div>
					<Text variant="caption" as="p">{$translate('settings.library.musicFolderFailed')}</Text>
					<Text variant="body-2" as="p" tabular>{scanResult.failed_count}</Text>
				</div>
			</div>
		{/if}
	</section>

	<!-- Library Organization Section -->
	<section>
		<Text variant="header-3" class="mb-2">{$translate('settings.library.organization')}</Text>
		<Text variant="caption" as="p" class="mb-2">{$translate('settings.library.organizationDescription')}</Text>
		<div class="flex gap-3">
			<button
				type="button"
				class="flex flex-1 flex-col items-center gap-2 rounded-lg border-2 p-4
				transition-colors {$settingsStore.libraryOrganization === 'date'
					? 'border-brand-primary bg-brand-muted'
					: 'border-stroke hover:cursor-pointer hover:border-text-tertiary'}"
				onclick={() => settingsStore.setLibraryOrganization('date')}
			>
				<Text variant="body-2" as="span">{$translate('settings.library.organizationDate')}</Text>
				<Text variant="caption" color="secondary">
					{$translate('settings.library.organizationDateDescription')}
				</Text>
			</button>
			<button
				type="button"
				class="flex flex-1 flex-col items-center gap-2 rounded-lg border-2 p-4
				transition-colors {$settingsStore.libraryOrganization === 'genre'
					? 'border-brand-primary bg-brand-muted'
					: 'border-stroke hover:cursor-pointer hover:border-text-tertiary'}"
				onclick={() => settingsStore.setLibraryOrganization('genre')}
			>
				<Text variant="body-2" as="span">{$translate('settings.library.organizationGenre')}</Text>
				<Text variant="caption" color="secondary">
					{$translate('settings.library.organizationGenreDescription')}
				</Text>
			</button>
		</div>
	</section>

	<!-- Key Notation Section -->
	<section>
		<Text variant="header-3" class="mb-2">{$translate('settings.library.keyNotation')}</Text>
		<Text variant="caption" as="p" class="mb-2">{$translate('settings.library.keyNotationDescription')}</Text>
		<div class="flex gap-3">
			<button
				type="button"
				class="flex flex-1 flex-col items-center gap-2 rounded-lg border-2 p-4
				transition-colors {$keyNotationFormat === 'openkey'
					? 'border-brand-primary bg-brand-muted'
					: 'border-stroke hover:cursor-pointer hover:border-text-tertiary'}"
				onclick={() => handleKeyNotationFormatChange('openkey')}
			>
				<Text variant="body-2" as="span">{$translate('settings.library.keyNotationOpenKey')}</Text>
				<Text variant="caption" color="secondary">1m, 1d, 4d</Text>
			</button>
			<button
				type="button"
				class="flex flex-1 flex-col items-center gap-2 rounded-lg border-2 p-4
				transition-colors {$keyNotationFormat === 'camelot'
					? 'border-brand-primary bg-brand-muted'
					: 'border-stroke hover:cursor-pointer hover:border-text-tertiary'}"
				onclick={() => handleKeyNotationFormatChange('camelot')}
			>
				<Text variant="body-2" as="span">{$translate('settings.library.keyNotationCamelot')}</Text>
				<Text variant="caption" color="secondary">8A, 8B, 11A</Text>
			</button>
			<button
				type="button"
				class="flex flex-1 flex-col items-center gap-2 rounded-lg border-2 p-4
				transition-colors {$keyNotationFormat === 'standard'
					? 'border-brand-primary bg-brand-muted'
					: 'border-stroke hover:cursor-pointer hover:border-text-tertiary'}"
				onclick={() => handleKeyNotationFormatChange('standard')}
			>
				<Text variant="body-2" as="span">{$translate('settings.library.keyNotationStandard')}</Text>
				<Text variant="caption" color="secondary">Am, C, F#m</Text>
			</button>
		</div>
	</section>

	<!-- Recalculate Keys Section -->
	<section>
		<Text variant="header-3" class="mb-2">{$translate('settings.library.recalcKeysTitle')}</Text>
		<Text variant="caption" as="p" class="mb-4">{$translate('settings.library.recalcKeysDesc')}</Text>

		{#if convertingKeys}
			<div class="flex items-center gap-2">
				<Spinner class="h-4 w-4" />
				<Text variant="body-2" as="p">
					{$translate('settings.library.recalcProgress', { values: { count: convertedKeyCount } })}
				</Text>
			</div>
		{:else}
			<Button variant="secondary" size="sm" onclick={handleRecalculateKeys}>
				{$translate('settings.library.recalcAction')}
			</Button>
		{/if}
	</section>

	<!-- Confirmation dialog for bulk key conversion -->
	{#if showRecalcConfirm}
		<div
			class="fixed inset-0 z-50 flex items-center justify-center bg-black/40"
			role="button"
			tabindex="-1"
			onclick={(e) => e.target === e.currentTarget && (showRecalcConfirm = false)}
			onkeydown={(e) => e.key === 'Escape' && (showRecalcConfirm = false)}
		>
			<div class="w-full max-w-sm rounded-lg border border-stroke-subtle bg-surface-1 p-6 shadow-xl">
				<Text variant="body-2" class="mb-4">{$translate('settings.library.recalcConfirm')}</Text>
				<div class="flex justify-end gap-3">
					<Button variant="ghost" size="sm" onclick={() => (showRecalcConfirm = false)}>
						{$translate('contextMenu.cancel')}
					</Button>
					<Button variant="secondary" size="sm" onclick={handleRecalcConfirmSubmit}>
						{$translate('contextMenu.ok')}
					</Button>
				</div>
			</div>
		</div>
	{/if}

	<!-- Analysis Section -->
	<section>
		<Text variant="header-3" class="mb-2">{$translate('settings.library.analysis')}</Text>
		<Text variant="caption" as="p" class="mb-2">{$translate('settings.library.autoAnalyzeOnImportDescription')}</Text>

		<!-- Auto-analyze on Import -->
		<Checkbox
			checked={$autoAnalyzeOnImport}
			onchange={handleAutoAnalyzeOnImportChange}
			label={$translate('settings.library.autoAnalyzeOnImport')}
		/>
	</section>

	<!-- Sync Section -->
	<section>
		<Text variant="header-3" class="mb-2">{$translate('settings.library.sync')}</Text>
		<Text variant="caption" as="p" class="mb-4">{$translate('settings.library.syncDescription')}</Text>

		<div class="space-y-3">
			<div>
				<Checkbox
					checked={$autoSyncOnConnect}
					onchange={handleAutoSyncOnConnectChange}
					label={$translate('settings.library.autoSyncOnConnect')}
				/>
				<Text variant="caption" as="p" class="mt-1 ml-6 text-text-tertiary">
					{$translate('settings.library.autoSyncOnConnectDescription')}
				</Text>
			</div>

			<div>
				<Checkbox
					checked={$autoSyncOnChange}
					onchange={handleAutoSyncOnChangeChange}
					label={$translate('settings.library.autoSyncOnChange')}
				/>
				<Text variant="caption" as="p" class="mt-1 ml-6 text-text-tertiary">
					{$translate('settings.library.autoSyncOnChangeDescription')}
				</Text>
			</div>
		</div>
	</section>

	<!-- Export Format Section -->
	<section>
		<Text variant="header-3" class="mb-2">{$translate('settings.library.exportFormat')}</Text>
		<Text variant="caption" as="p" class="mb-2">{$translate('settings.library.exportFormatDescription')}</Text>
		<div class="flex gap-3">
			<button
				type="button"
				class="flex flex-1 flex-col items-center gap-2 rounded-lg border-2 p-4
				transition-colors {$exportFormat === 'pdb'
					? 'border-brand-primary bg-brand-muted'
					: 'border-stroke hover:cursor-pointer hover:border-text-tertiary'}"
				onclick={() => handleExportFormatChange('pdb')}
			>
				<Text variant="body-2" as="span">{$translate('settings.library.exportFormatPdb')}</Text>
				<Text variant="caption" color="secondary">{$translate('settings.library.exportFormatPdbDescription')}</Text>
			</button>
			<button
				type="button"
				class="flex flex-1 flex-col items-center gap-2 rounded-lg border-2 p-4
				transition-colors {$exportFormat === 'device_library_plus'
					? 'border-brand-primary bg-brand-muted'
					: 'border-stroke hover:cursor-pointer hover:border-text-tertiary'}"
				onclick={() => handleExportFormatChange('device_library_plus')}
			>
				<Text variant="body-2" as="span">{$translate('settings.library.exportFormatDeviceLibraryPlus')}</Text>
				<Text variant="caption" color="secondary"
					>{$translate('settings.library.exportFormatDeviceLibraryPlusDescription')}</Text
				>
			</button>
		</div>
	</section>

	<!-- Ignored Devices Section -->
	<section>
		<Text variant="header-3" class="mb-2">{$translate('settings.library.ignoredDevices')}</Text>
		<Text variant="caption" as="p" class="mb-4">{$translate('settings.library.ignoredDevicesDescription')}</Text>

		{#if ignoredDevicesWithInfo.length === 0}
			<Text variant="caption" class="text-text-tertiary italic">
				{$translate('settings.library.noIgnoredDevices')}
			</Text>
		{:else}
			<div class="space-y-2">
				{#each ignoredDevicesWithInfo as deviceInfo (deviceInfo.id)}
					<DeviceItem
						device={deviceInfo.device}
						ignored={true}
						isConnected={deviceInfo.isConnected}
						onUnignore={() => handleUnignoreDevice(deviceInfo.id)}
					/>
				{/each}
			</div>
		{/if}
	</section>
</div>
