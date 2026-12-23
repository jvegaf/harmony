import { describe, it, expect } from 'vitest'
import { buildSearchQuery, buildSearchUrl, sanitizeSearchTitle, validateSearchEngineTemplate } from './searchEngine'

describe('sanitizeSearchTitle', () => {
	it('drops a single parenthesized segment such as (Original Mix)', () => {
		expect(sanitizeSearchTitle('Track Name (Original Mix)')).toBe('Track Name')
		expect(sanitizeSearchTitle('Track Name (Remix)')).toBe('Track Name')
		expect(sanitizeSearchTitle('Track Name (feat. X)')).toBe('Track Name')
	})

	it('drops every parenthesized segment and collapses the resulting whitespace', () => {
		expect(sanitizeSearchTitle('  Track  (Original Mix)  Name  (feat. X)  (2020)  ')).toBe('Track Name')
	})

	it('drops nested parenthesized groups completely', () => {
		expect(sanitizeSearchTitle('Track (feat. X (Remix))')).toBe('Track')
		expect(sanitizeSearchTitle('Track (feat. X (Remix)) (Original Mix)')).toBe('Track')
		expect(sanitizeSearchTitle('Track (A (B (C))) Name')).toBe('Track Name')
	})

	it('leaves a title without parentheses trimmed with single spaces', () => {
		expect(sanitizeSearchTitle('  Track   Name  ')).toBe('Track Name')
	})

	it('preserves accented and unicode characters', () => {
		expect(sanitizeSearchTitle('  Café   del  Mar (Remix)  ')).toBe('Café del Mar')
		expect(sanitizeSearchTitle('日本の  曲 (Extended Mix)')).toBe('日本の 曲')
	})

	it('returns an empty string for empty or whitespace-only input', () => {
		expect(sanitizeSearchTitle('')).toBe('')
		expect(sanitizeSearchTitle('   ')).toBe('')
		expect(sanitizeSearchTitle('(Original Mix)')).toBe('')
	})
})

describe('buildSearchQuery', () => {
	it('combines artist and sanitized title in that order', () => {
		expect(buildSearchQuery('Artiste', 'Track Name (Original Mix)')).toBe('Artiste%20Track%20Name')
	})

	it('URL-encodes & and + characters', () => {
		expect(buildSearchQuery('A&B', 'C+D (Remix)')).toBe('A%26B%20C%2BD')
	})

	it('URL-encodes accented and unicode artist names', () => {
		expect(buildSearchQuery('Björk', 'Jóga (Remix)')).toBe('Bj%C3%B6rk%20J%C3%B3ga')
		expect(buildSearchQuery('東京', '曲 (Original Mix)')).toBe('%E6%9D%B1%E4%BA%AC%20%E6%9B%B2')
	})

	it('handles empty artist or title without stray spaces', () => {
		expect(buildSearchQuery('', 'Track (Remix)')).toBe('Track')
		expect(buildSearchQuery('Artist', '')).toBe('Artist')
		expect(buildSearchQuery('', '')).toBe('')
	})
})

describe('buildSearchUrl', () => {
	const query = encodeURIComponent('A&B Track')

	it('replaces a single {query} placeholder with the encoded query', () => {
		expect(buildSearchUrl('https://www.beatport.com/search/tracks?q={query}', 'A&B', 'Track (Original Mix)')).toBe(
			`https://www.beatport.com/search/tracks?q=${query}`
		)
	})

	it('replaces every {query} occurrence in the template', () => {
		expect(buildSearchUrl('https://example.com/search?q={query}&ref={query}', 'A&B', 'Track (Remix)')).toBe(
			`https://example.com/search?q=${query}&ref=${query}`
		)
	})

	it('leaves a template without {query} unchanged', () => {
		expect(buildSearchUrl('https://example.com/search', 'A&B', 'Track')).toBe('https://example.com/search')
	})
})

describe('validateSearchEngineTemplate', () => {
	it('returns null for templates with a parseable URL and {query}', () => {
		expect(validateSearchEngineTemplate('https://www.beatport.com/search/tracks?q={query}')).toBeNull()
		expect(validateSearchEngineTemplate('https://example.com/?q={query}&ref={query}')).toBeNull()
		expect(validateSearchEngineTemplate('  https://example.com/search?q={query}  ')).toBeNull()
	})

	it("returns 'required' for an empty or whitespace-only template", () => {
		expect(validateSearchEngineTemplate('')).toBe('required')
		expect(validateSearchEngineTemplate('   ')).toBe('required')
	})

	it("returns 'missingPlaceholder' when {query} is absent", () => {
		expect(validateSearchEngineTemplate('https://example.com/search')).toBe('missingPlaceholder')
		expect(validateSearchEngineTemplate('not a url')).toBe('missingPlaceholder')
	})

	it("returns 'invalidUrl' when the substituted template is not a parseable URL", () => {
		expect(validateSearchEngineTemplate('{query}')).toBe('invalidUrl')
		expect(validateSearchEngineTemplate('https://:invalid?q={query}')).toBe('invalidUrl')
		expect(validateSearchEngineTemplate('::not a url:: {query}')).toBe('invalidUrl')
	})

	it("returns 'invalidUrl' when the template only parses with the literal 'test' and not with an encoded query", () => {
		expect(validateSearchEngineTemplate('https://{query}.example.com/search')).toBe('invalidUrl')
	})
})
