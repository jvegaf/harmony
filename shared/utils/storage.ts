// Persisted localStorage helpers.
//
// The product rename moved every key from the `crate:` prefix to `harmony:`. S4: a
// pre-rename install already has `crate:*` entries, so reads fall back to the legacy
// key when the new one is missing; writes always go to the new key.
const STORAGE_PREFIX = 'harmony:'
const LEGACY_STORAGE_PREFIX = 'crate:'

/** Read `harmony:<key>`, falling back to the pre-rename `crate:<key>` entry. */
function getItemWithLegacy(key: string): string | null {
	return localStorage.getItem(STORAGE_PREFIX + key) ?? localStorage.getItem(LEGACY_STORAGE_PREFIX + key)
}

export function getStoredSet(key: string): Set<string> {
	try {
		const stored = getItemWithLegacy(key)
		if (stored) {
			const parsed = JSON.parse(stored)
			if (Array.isArray(parsed)) {
				return new Set(parsed)
			}
		}
	} catch {
		// Ignore parse errors, return empty set
	}
	return new Set()
}

export function setStoredSet(key: string, value: Set<string>): void {
	try {
		localStorage.setItem(STORAGE_PREFIX + key, JSON.stringify([...value]))
	} catch {
		// Ignore storage errors (e.g., quota exceeded)
	}
}

export function getStoredArray(key: string): string[] {
	try {
		const stored = getItemWithLegacy(key)
		if (stored) {
			const parsed = JSON.parse(stored)
			if (Array.isArray(parsed)) {
				return parsed
			}
		}
	} catch {
		// Ignore parse errors, return empty array
	}
	return []
}

export function setStoredArray(key: string, value: string[]): void {
	try {
		localStorage.setItem(STORAGE_PREFIX + key, JSON.stringify(value))
	} catch {
		// Ignore storage errors (e.g., quota exceeded)
	}
}

export function removeStored(key: string): void {
	try {
		// Clear both keys: with the legacy fallback in getItemWithLegacy, leaving the
		// pre-rename `crate:<key>` entry behind would resurrect a removed value.
		localStorage.removeItem(STORAGE_PREFIX + key)
		localStorage.removeItem(LEGACY_STORAGE_PREFIX + key)
	} catch {
		// Ignore storage errors
	}
}

export function getStoredNumber(key: string, defaultValue: number): number {
	try {
		const stored = getItemWithLegacy(key)
		if (stored !== null) {
			const parsed = Number(stored)
			if (!isNaN(parsed)) {
				return parsed
			}
		}
	} catch {
		// Ignore parse errors
	}
	return defaultValue
}

export function setStoredNumber(key: string, value: number): void {
	try {
		localStorage.setItem(STORAGE_PREFIX + key, String(value))
	} catch {
		// Ignore storage errors (e.g., quota exceeded)
	}
}

export function getStoredString<T extends string>(key: string, defaultValue: T, validValues?: T[]): T {
	try {
		const stored = getItemWithLegacy(key)
		if (stored !== null) {
			if (validValues && !validValues.includes(stored as T)) {
				return defaultValue
			}
			return stored as T
		}
	} catch {
		// Ignore parse errors
	}
	return defaultValue
}

export function setStoredString(key: string, value: string): void {
	try {
		localStorage.setItem(STORAGE_PREFIX + key, value)
	} catch {
		// Ignore storage errors (e.g., quota exceeded)
	}
}

export function getStoredBoolean(key: string, defaultValue: boolean): boolean {
	try {
		const stored = getItemWithLegacy(key)
		if (stored !== null) {
			return stored === 'true'
		}
	} catch {
		// Ignore parse errors
	}
	return defaultValue
}

export function setStoredBoolean(key: string, value: boolean): void {
	try {
		localStorage.setItem(STORAGE_PREFIX + key, String(value))
	} catch {
		// Ignore storage errors (e.g., quota exceeded)
	}
}
