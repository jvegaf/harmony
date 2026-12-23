import { setDialogConflictingItemsEnabled } from '../api/app'

const EDITABLE_ROLES = new Set(['textbox', 'combobox', 'searchbox'])

/** Check whether an element or its nearest explicit ancestor is contenteditable. */
export function isContentEditable(element: Element | null): boolean {
	for (let current: Element | null = element; current; current = current.parentElement) {
		const contentEditable = current.getAttribute('contenteditable')?.toLowerCase()
		if (contentEditable === undefined || contentEditable === 'inherit') continue
		return contentEditable !== 'false'
	}
	return false
}

function isEditableElement(element: Element | null): boolean {
	if (!element) return false
	if (
		element instanceof HTMLInputElement ||
		element instanceof HTMLTextAreaElement ||
		element instanceof HTMLSelectElement ||
		EDITABLE_ROLES.has(element.getAttribute('role')?.toLowerCase() ?? '')
	) {
		return true
	}

	return isContentEditable(element)
}

/**
 * Check if the currently focused element is an editable field (input, textarea,
 * select, contenteditable or a textbox/combobox/searchbox role).
 * Used to prevent keyboard shortcuts from triggering while typing.
 */
export function isInputFocused(): boolean {
	return isEditableElement(document.activeElement)
}

let nativeDialogOpen = false

/**
 * Check if a native OS file dialog is currently open.
 * Used to prevent keyboard shortcuts from firing while navigating the dialog.
 */
export function isNativeDialogOpen(): boolean {
	return nativeDialogOpen
}

/**
 * Wrap a native dialog call (open/save) so keyboard shortcuts are suppressed
 * for the duration of the dialog. Disables native menu accelerators that would
 * steal key events (arrows, Space, etc.) from the dialog.
 */
export async function withNativeDialog<T>(fn: () => Promise<T>): Promise<T> {
	nativeDialogOpen = true
	await setDialogConflictingItemsEnabled(false)
	try {
		return await fn()
	} finally {
		nativeDialogOpen = false
		await setDialogConflictingItemsEnabled(true)
	}
}
