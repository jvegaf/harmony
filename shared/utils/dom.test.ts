import { afterEach, describe, expect, it } from 'vitest'
import { isContentEditable, isInputFocused } from './dom'

afterEach(() => {
	document.body.innerHTML = ''
	document.body.focus()
})

describe('isInputFocused', () => {
	it('recognizes input, textarea and select', () => {
		for (const tag of ['input', 'textarea', 'select'] as const) {
			const element = document.createElement(tag)
			document.body.append(element)
			element.focus()
			expect(isInputFocused(), `${tag} should count as editable`).toBe(true)
		}
	})

	it('recognizes a contenteditable host and a descendant of one', () => {
		const host = document.createElement('div')
		host.setAttribute('contenteditable', 'true')
		const child = document.createElement('span')
		child.tabIndex = -1
		child.textContent = 'tag'
		host.append(child)
		document.body.append(host)

		host.focus()
		expect(isInputFocused()).toBe(true)

		child.focus()
		expect(isInputFocused()).toBe(true)
	})

	it('recognizes textbox, combobox and searchbox roles', () => {
		for (const role of ['textbox', 'combobox', 'searchbox']) {
			const element = document.createElement('div')
			element.setAttribute('role', role)
			element.tabIndex = -1
			document.body.append(element)
			element.focus()
			expect(isInputFocused(), `role=${role} should count as editable`).toBe(true)
		}
	})

	it('does not count a plain div or the body', () => {
		const div = document.createElement('div')
		div.tabIndex = -1
		document.body.append(div)
		div.focus()
		expect(isInputFocused()).toBe(false)

		document.body.focus()
		expect(isInputFocused()).toBe(false)
	})
})

describe('isContentEditable', () => {
	it('recognizes truthy and empty contenteditable values and rejects false', () => {
		for (const value of ['true', '', 'plaintext-only']) {
			const element = document.createElement('div')
			element.setAttribute('contenteditable', value)
			expect(isContentEditable(element), `contenteditable="${value}" should be editable`).toBe(true)
		}
		const disabled = document.createElement('div')
		disabled.setAttribute('contenteditable', 'false')
		expect(isContentEditable(disabled)).toBe(false)
	})

	it('walks ancestors through missing or inherit values and stops at the nearest explicit value', () => {
		const host = document.createElement('div')
		host.setAttribute('contenteditable', 'true')
		const inherit = document.createElement('div')
		inherit.setAttribute('contenteditable', 'inherit')
		const plain = document.createElement('span')
		const child = document.createElement('em')
		host.append(inherit)
		inherit.append(plain)
		plain.append(child)
		expect(isContentEditable(child)).toBe(true)

		const optOut = document.createElement('div')
		optOut.setAttribute('contenteditable', 'false')
		child.append(optOut)
		expect(isContentEditable(optOut)).toBe(false)
	})

	it('returns false for plain elements and null', () => {
		expect(isContentEditable(document.createElement('div'))).toBe(false)
		expect(isContentEditable(null)).toBe(false)
	})
})
