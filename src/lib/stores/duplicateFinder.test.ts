import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import type { DuplicateGroup, DuplicateTrackRef } from '$shared/types'

const api = vi.hoisted(() => ({
	findDuplicates: vi.fn(),
	deleteTracks: vi.fn(async (_ids: string[], _deleteFiles: boolean) => {}),
}))

vi.mock('$shared/api/library', () => ({
	findDuplicates: api.findDuplicates,
	deleteTracks: api.deleteTracks,
}))

import { libraryStore } from '$lib/stores/library'
import { duplicateFinder, duplicateFinderNavigation, isLastRemainingMember } from './duplicateFinder'

function ref(id: string): DuplicateTrackRef {
	return {
		trackId: id,
		filePath: `/music/${id}.mp3`,
		title: `Song ${id}`,
		artist: 'Artist',
		durationMs: 180_000,
		relativePath: null,
		artworkPath: null,
		bitrate: null,
	}
}

function group(id: string, members: string[]): DuplicateGroup {
	return { id, tracks: members.map(ref) }
}

async function scanWith(groups: DuplicateGroup[]) {
	api.findDuplicates.mockResolvedValue({ groups })
	await duplicateFinder.scan()
}

describe('duplicateFinder selection rules', () => {
	beforeEach(() => {
		duplicateFinder.reset()
		api.findDuplicates.mockReset()
		api.deleteTracks.mockReset()
		api.deleteTracks.mockResolvedValue(undefined)
	})

	it('never allows selecting every member of a group and disables the last remaining member', async () => {
		await scanWith([group('g1', ['a', 'b', 'c'])])

		duplicateFinder.toggleSelection('g1', 'a')
		duplicateFinder.toggleSelection('g1', 'b')

		expect(get(duplicateFinder).selected.g1).toEqual(['a', 'b'])
		expect(isLastRemainingMember(get(duplicateFinder).groups[0], 'c', ['a', 'b'])).toBe(true)
		expect(isLastRemainingMember(get(duplicateFinder).groups[0], 'a', ['a', 'b'])).toBe(false)

		duplicateFinder.toggleSelection('g1', 'c')

		expect(get(duplicateFinder).selected.g1).toEqual(['a', 'b'])
	})

	it('allows a member to be unselected again, re-enabling the previous last member', async () => {
		await scanWith([group('g1', ['a', 'b'])])

		duplicateFinder.toggleSelection('g1', 'a')
		expect(isLastRemainingMember(get(duplicateFinder).groups[0], 'b', ['a'])).toBe(true)

		duplicateFinder.toggleSelection('g1', 'a')
		expect(get(duplicateFinder).selected.g1).toEqual([])
		expect(isLastRemainingMember(get(duplicateFinder).groups[0], 'b', [])).toBe(false)
	})
})

describe('duplicateFinder confirmation gate', () => {
	beforeEach(() => {
		duplicateFinder.reset()
		api.findDuplicates.mockReset()
		api.deleteTracks.mockReset()
		api.deleteTracks.mockResolvedValue(undefined)
	})

	it('does not delete anything until the user requests and confirms the deletion', async () => {
		await scanWith([group('g1', ['a', 'b'])])
		duplicateFinder.toggleSelection('g1', 'a')

		expect(await duplicateFinder.confirmDeletion()).toBe(false)
		expect(api.deleteTracks).not.toHaveBeenCalled()

		duplicateFinder.requestDeletion()
		duplicateFinder.cancelDeletion()

		expect(await duplicateFinder.confirmDeletion()).toBe(false)
		expect(api.deleteTracks).not.toHaveBeenCalled()
	})

	it('deletes only the selected tracks via the existing delete-from-disk command', async () => {
		await scanWith([group('g1', ['a', 'b'])])
		duplicateFinder.toggleSelection('g1', 'a')
		duplicateFinder.requestDeletion()

		expect(await duplicateFinder.confirmDeletion()).toBe(true)
		expect(api.deleteTracks).toHaveBeenCalledTimes(1)
		expect(api.deleteTracks).toHaveBeenCalledWith(['a'], true)
	})
})

describe('duplicateFinder group cleanup', () => {
	beforeEach(() => {
		duplicateFinder.reset()
		libraryStore.reset()
		api.findDuplicates.mockReset()
		api.deleteTracks.mockReset()
		api.deleteTracks.mockResolvedValue(undefined)
	})

	afterEach(() => {
		vi.restoreAllMocks()
	})

	it('drops deleted members and groups left without a duplicate pair, keeping the rest', async () => {
		await scanWith([group('g1', ['a', 'b', 'c', 'd']), group('g2', ['x', 'y'])])
		duplicateFinder.toggleSelection('g1', 'a')
		duplicateFinder.toggleSelection('g1', 'b')
		duplicateFinder.toggleSelection('g2', 'x')
		duplicateFinder.requestDeletion()

		expect(await duplicateFinder.confirmDeletion()).toBe(true)
		expect(api.deleteTracks).toHaveBeenCalledWith(['a', 'b', 'x'], true)

		const state = get(duplicateFinder)
		expect(state.groups).toEqual([group('g1', ['c', 'd'])])
		expect(state.selected).toEqual({})
		expect(state.confirmOpen).toBe(false)
		expect(state.scanned).toBe(true)
	})

	it('keeps the groups, selection and confirmation closed when the deletion fails', async () => {
		await scanWith([group('g1', ['a', 'b', 'c'])])
		duplicateFinder.toggleSelection('g1', 'a')
		duplicateFinder.requestDeletion()
		api.deleteTracks.mockRejectedValueOnce(new Error('disk is read-only'))

		expect(await duplicateFinder.confirmDeletion()).toBe(false)
		const state = get(duplicateFinder)
		expect(state.groups).toEqual([group('g1', ['a', 'b', 'c'])])
		expect(state.selected.g1).toEqual(['a'])
		expect(state.confirmOpen).toBe(false)
		expect(state.deleteError).toContain('disk is read-only')
	})

	it('keeps groups and selection when the library delete resolves false without throwing', async () => {
		await scanWith([group('g1', ['a', 'b', 'c'])])
		duplicateFinder.toggleSelection('g1', 'a')
		duplicateFinder.requestDeletion()
		const deleteSpy = vi.spyOn(libraryStore, 'deleteTracks').mockResolvedValueOnce(false)

		expect(await duplicateFinder.confirmDeletion()).toBe(false)
		expect(deleteSpy).toHaveBeenCalledWith(['a'], true)

		const state = get(duplicateFinder)
		expect(state.groups).toEqual([group('g1', ['a', 'b', 'c'])])
		expect(state.selected.g1).toEqual(['a'])
		expect(state.confirmOpen).toBe(false)
		expect(state.deleteError).toContain('Failed to delete tracks')
	})
})

describe('duplicateFinder scan', () => {
	beforeEach(() => {
		duplicateFinder.reset()
		api.findDuplicates.mockReset()
		api.deleteTracks.mockReset()
	})

	it('reports scan failures without mutating groups or deleting anything', async () => {
		api.findDuplicates.mockRejectedValue(new Error('backend unavailable'))

		await duplicateFinder.scan()

		const state = get(duplicateFinder)
		expect(state.error).toContain('backend unavailable')
		expect(state.groups).toEqual([])
		expect(state.loading).toBe(false)
		expect(api.deleteTracks).not.toHaveBeenCalled()
	})
})

describe('duplicateFinder stale-result invalidation', () => {
	beforeEach(() => {
		duplicateFinder.reset()
		duplicateFinderNavigation.close()
		api.findDuplicates.mockReset()
		api.deleteTracks.mockReset()
		api.deleteTracks.mockResolvedValue(undefined)
	})

	it('clears previous groups, selection and confirmation when a rescan fails', async () => {
		api.findDuplicates.mockResolvedValueOnce({ groups: [group('g1', ['a', 'b'])] })
		await duplicateFinder.scan()
		duplicateFinder.toggleSelection('g1', 'a')
		duplicateFinder.requestDeletion()
		expect(get(duplicateFinder).confirmOpen).toBe(true)

		api.findDuplicates.mockRejectedValueOnce(new Error('backend unavailable'))
		await duplicateFinder.scan()

		const state = get(duplicateFinder)
		expect(state.groups).toEqual([])
		expect(state.selected).toEqual({})
		expect(state.confirmOpen).toBe(false)
		expect(state.scanned).toBe(false)
		expect(state.error).toContain('backend unavailable')
		expect(await duplicateFinder.confirmDeletion()).toBe(false)
		expect(api.deleteTracks).not.toHaveBeenCalled()
	})

	it('invalidates scan results and selection when leaving the view, so reopening starts fresh', async () => {
		await scanWith([group('g1', ['a', 'b'])])
		duplicateFinder.toggleSelection('g1', 'a')
		duplicateFinder.requestDeletion()
		duplicateFinderNavigation.open()
		expect(get(duplicateFinder).groups).toHaveLength(1)

		duplicateFinderNavigation.close()
		duplicateFinderNavigation.open()

		const state = get(duplicateFinder)
		expect(state.groups).toEqual([])
		expect(state.selected).toEqual({})
		expect(state.confirmOpen).toBe(false)
		expect(state.deleteError).toBeNull()
		expect(state.scanned).toBe(false)
		expect(await duplicateFinder.confirmDeletion()).toBe(false)
		expect(api.deleteTracks).not.toHaveBeenCalled()
	})

	it('ignores an in-flight scan result after leaving the view', async () => {
		let resolveScan!: (value: { groups: DuplicateGroup[] }) => void
		api.findDuplicates.mockImplementationOnce(
			() => new Promise<{ groups: DuplicateGroup[] }>((resolve) => (resolveScan = resolve))
		)
		const pending = duplicateFinder.scan()
		duplicateFinderNavigation.close()
		duplicateFinderNavigation.open()

		resolveScan({ groups: [group('g1', ['a', 'b'])] })
		await pending

		const state = get(duplicateFinder)
		expect(state.groups).toEqual([])
		expect(state.selected).toEqual({})
		expect(state.scanned).toBe(false)
		expect(state.loading).toBe(false)
		expect(await duplicateFinder.confirmDeletion()).toBe(false)
		expect(api.deleteTracks).not.toHaveBeenCalled()
	})

	it('does not let an older scan overwrite a newer result', async () => {
		let resolveOld!: (value: { groups: DuplicateGroup[] }) => void
		let resolveNew!: (value: { groups: DuplicateGroup[] }) => void
		api.findDuplicates
			.mockImplementationOnce(() => new Promise<{ groups: DuplicateGroup[] }>((resolve) => (resolveOld = resolve)))
			.mockImplementationOnce(() => new Promise<{ groups: DuplicateGroup[] }>((resolve) => (resolveNew = resolve)))
		const oldScan = duplicateFinder.scan()
		duplicateFinderNavigation.close()
		duplicateFinderNavigation.open()
		const newScan = duplicateFinder.scan()

		const newer = [group('new', ['n1', 'n2'])]
		resolveNew({ groups: newer })
		await newScan
		expect(get(duplicateFinder).groups).toEqual(newer)

		resolveOld({ groups: [group('old', ['o1', 'o2'])] })
		await oldScan
		expect(get(duplicateFinder).groups).toEqual(newer)
	})
})
