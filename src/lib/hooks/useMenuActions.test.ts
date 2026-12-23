import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useMenuActions, type MenuActionHandlers } from './useMenuActions'
import { onMenuAction } from '$shared/api/menu'
import type { MenuAction } from '$shared/api/menu'

vi.mock('$shared/api/menu', () => ({ onMenuAction: vi.fn() }))
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: vi.fn() }))
vi.mock('$lib/stores', () => ({ uiStore: { isOnboarding: false } }))
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

function createHandlers(): MenuActionHandlers {
	return {
		onImport: vi.fn(async () => {}),
		onCreatePlaylist: vi.fn(),
		onCreateFolder: vi.fn(),
		onSelectAll: vi.fn(),
		onPlayPause: vi.fn(),
		onStop: vi.fn(),
		onNextTrack: vi.fn(),
		onPreviousTrack: vi.fn(),
		onSeekForward: vi.fn(),
		onSeekBackward: vi.fn(),
		onFineSeekForward: vi.fn(),
		onFineSeekBackward: vi.fn(),
		onVolumeUp: vi.fn(),
		onVolumeDown: vi.fn(),
		onToggleMute: vi.fn(),
		onOpenSettings: vi.fn(),
		onQuickExport: vi.fn(),
		onJumpToPlayingTrack: vi.fn(),
		onToggleEditor: vi.fn(),
		onToggleQueue: vi.fn(),
	}
}

let menuHandler: ((action: MenuAction) => void) | undefined
let currentHandlers: MenuActionHandlers | undefined
let cleanup: (() => void) | undefined

beforeEach(async () => {
	document.body.innerHTML = ''
	vi.mocked(onMenuAction).mockImplementation(async (handler) => {
		menuHandler = handler
		return () => {
			menuHandler = undefined
		}
	})
	currentHandlers = createHandlers()
	cleanup = await useMenuActions(currentHandlers)
})

afterEach(() => {
	cleanup?.()
	cleanup = undefined
	menuHandler = undefined
	currentHandlers = undefined
	document.body.innerHTML = ''
	window.getSelection()?.removeAllRanges()
})

function fire(action: MenuAction): void {
	if (!menuHandler) throw new Error('menu handler not registered')
	menuHandler(action)
}

function handlers(): MenuActionHandlers {
	if (!currentHandlers) throw new Error('handlers not initialized')
	return currentHandlers
}

function focusElement<T extends HTMLElement>(element: T): T {
	document.body.append(element)
	element.focus()
	return element
}

describe('useMenuActions select_all', () => {
	it('selects content of a focused contenteditable via the Selection API without throwing', () => {
		const editable = document.createElement('div')
		editable.setAttribute('contenteditable', 'true')
		editable.textContent = 'genre tag'
		focusElement(editable)

		expect(() => fire('select_all')).not.toThrow()
		expect(handlers().onSelectAll).not.toHaveBeenCalled()
		expect(window.getSelection()?.toString()).toBe('genre tag')
	})

	it('does not throw when a descendant of a contenteditable is focused', () => {
		const host = document.createElement('div')
		host.setAttribute('contenteditable', 'true')
		focusElement(host)
		const child = document.createElement('span')
		child.tabIndex = -1
		child.textContent = 'tag'
		host.append(child)
		child.focus()

		expect(() => fire('select_all')).not.toThrow()
		expect(handlers().onSelectAll).not.toHaveBeenCalled()
		expect(window.getSelection()?.toString()).toBe('tag')
	})

	it('does not throw when a select element is focused', () => {
		const select = focusElement(document.createElement('select'))
		select.append(new Option('One', '1'), new Option('Two', '2'))

		expect(() => fire('select_all')).not.toThrow()
		expect(handlers().onSelectAll).not.toHaveBeenCalled()
	})

	it('does not throw when a textbox-role element is focused', () => {
		const textbox = document.createElement('div')
		textbox.setAttribute('role', 'textbox')
		textbox.tabIndex = -1
		focusElement(textbox)

		expect(() => fire('select_all')).not.toThrow()
		expect(handlers().onSelectAll).not.toHaveBeenCalled()
	})

	it('keeps calling .select() on a focused input', () => {
		const input = focusElement(document.createElement('input'))
		input.value = 'tag'
		const selectSpy = vi.spyOn(input, 'select')

		fire('select_all')

		expect(selectSpy).toHaveBeenCalledTimes(1)
		expect(handlers().onSelectAll).not.toHaveBeenCalled()
	})

	it('keeps calling .select() on a focused textarea', () => {
		const textarea = focusElement(document.createElement('textarea'))
		textarea.value = 'notes'
		const selectSpy = vi.spyOn(textarea, 'select')

		fire('select_all')

		expect(selectSpy).toHaveBeenCalledTimes(1)
		expect(handlers().onSelectAll).not.toHaveBeenCalled()
	})

	it('falls back to track selection when focus is not in an editable element', () => {
		const div = focusElement(document.createElement('div'))
		div.tabIndex = -1

		fire('select_all')

		expect(handlers().onSelectAll).toHaveBeenCalledTimes(1)
	})

	it('honors contenteditable="false" and inherit ancestors via the shared typing guard', () => {
		const host = document.createElement('div')
		host.setAttribute('contenteditable', 'true')
		const inherit = document.createElement('div')
		inherit.setAttribute('contenteditable', 'inherit')
		const optOut = document.createElement('div')
		optOut.setAttribute('contenteditable', 'false')
		optOut.textContent = 'not editable'
		host.append(inherit)
		inherit.append(optOut)
		focusElement(host)
		optOut.tabIndex = -1
		optOut.focus()

		fire('select_all')
		expect(handlers().onSelectAll).toHaveBeenCalledTimes(1)
		expect(window.getSelection()?.toString()).toBe('')
	})
})
