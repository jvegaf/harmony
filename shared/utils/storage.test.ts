// Storage helpers (shared/utils/storage.ts) — S4 legacy-key adoption.
//
// The product rename moved every persisted `localStorage` key from the `crate:`
// prefix to `harmony:`. A pre-rename install already has `crate:*` entries, so reads
// must fall back to the legacy key when the new one is missing, and writes must go to
// the new key only.
import { describe, expect, it, beforeEach } from 'vitest'
import {
	getStoredArray,
	getStoredBoolean,
	getStoredNumber,
	getStoredSet,
	getStoredString,
	removeStored,
	setStoredArray,
	setStoredBoolean,
	setStoredNumber,
	setStoredSet,
	setStoredString,
} from './storage'

describe('storage legacy-key adoption', () => {
	beforeEach(() => {
		localStorage.clear()
	})

	it('getStoredSet falls back to the legacy crate: key when harmony: is missing', () => {
		localStorage.setItem('crate:tagSelection', JSON.stringify(['a', 'b']))
		expect([...getStoredSet('tagSelection')].sort()).toEqual(['a', 'b'])
	})

	it('getStoredSet prefers the harmony: key over the legacy key', () => {
		localStorage.setItem('harmony:tagSelection', JSON.stringify(['new']))
		localStorage.setItem('crate:tagSelection', JSON.stringify(['legacy']))
		expect([...getStoredSet('tagSelection')]).toEqual(['new'])
	})

	it('setStoredSet writes the harmony: key only', () => {
		setStoredSet('tagSelection', new Set(['x']))
		expect(localStorage.getItem('harmony:tagSelection')).toBe('["x"]')
		expect(localStorage.getItem('crate:tagSelection')).toBeNull()
	})

	it('getStoredArray falls back to the legacy crate: key', () => {
		localStorage.setItem('crate:list', JSON.stringify(['a']))
		expect(getStoredArray('list')).toEqual(['a'])
	})

	it('setStoredArray writes the harmony: key only', () => {
		setStoredArray('list', ['a'])
		expect(localStorage.getItem('harmony:list')).toBe('["a"]')
		expect(localStorage.getItem('crate:list')).toBeNull()
	})

	it('getStoredNumber falls back to the legacy crate: key', () => {
		localStorage.setItem('crate:n', '42')
		expect(getStoredNumber('n', 0)).toBe(42)
	})

	it('setStoredNumber writes the harmony: key only', () => {
		setStoredNumber('n', 42)
		expect(localStorage.getItem('harmony:n')).toBe('42')
		expect(localStorage.getItem('crate:n')).toBeNull()
	})

	it('getStoredString falls back to the legacy crate: key', () => {
		localStorage.setItem('crate:s', 'v')
		expect(getStoredString('s', 'default')).toBe('v')
	})

	it('setStoredString writes the harmony: key only', () => {
		setStoredString('s', 'v')
		expect(localStorage.getItem('harmony:s')).toBe('v')
		expect(localStorage.getItem('crate:s')).toBeNull()
	})

	it('getStoredBoolean falls back to the legacy crate: key', () => {
		localStorage.setItem('crate:b', 'true')
		expect(getStoredBoolean('b', false)).toBe(true)
	})

	it('setStoredBoolean writes the harmony: key only', () => {
		setStoredBoolean('b', true)
		expect(localStorage.getItem('harmony:b')).toBe('true')
		expect(localStorage.getItem('crate:b')).toBeNull()
	})
})

describe('removeStored clears both key generations', () => {
	beforeEach(() => {
		localStorage.clear()
	})

	// With the legacy fallback in place, a removed value must not resurrect from the
	// pre-rename `crate:` entry on the next read.
	it('removes the legacy crate: entry too', () => {
		localStorage.setItem('crate:list', JSON.stringify(['legacy']))
		removeStored('list')
		expect(localStorage.getItem('crate:list')).toBeNull()
		expect(localStorage.getItem('harmony:list')).toBeNull()
		expect(getStoredArray('list')).toEqual([])
	})
})
