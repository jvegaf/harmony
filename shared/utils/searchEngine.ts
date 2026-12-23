export type SearchEngineTemplateError = 'required' | 'missingPlaceholder' | 'invalidUrl'

const QUERY_PLACEHOLDER = '{query}'

/** Drops every parenthesized segment and collapses whitespace, matching old_harm's SanitizedTitle. */
export function sanitizeSearchTitle(title: string): string {
	return title
		.replace(/\s*\([^)]*\)/gi, '')
		.trim()
		.replace(/\s+/g, ' ')
}

/** Encodes `${artist} ${sanitizeSearchTitle(title)}` for use as a URL query value. */
export function buildSearchQuery(artist: string, title: string): string {
	return encodeURIComponent(`${artist} ${sanitizeSearchTitle(title)}`.trim())
}

/** Replaces every `{query}` occurrence in the template with the encoded query. */
export function buildSearchUrl(template: string, artist: string, title: string): string {
	return template.replace(/\{query\}/g, buildSearchQuery(artist, title))
}

/** Machine-readable validation error key for a search engine URL template, or null when valid. */
export function validateSearchEngineTemplate(template: string): SearchEngineTemplateError | null {
	const trimmed = template.trim()
	if (!trimmed) return 'required'
	if (!trimmed.includes(QUERY_PLACEHOLDER)) return 'missingPlaceholder'
	try {
		new URL(trimmed.replace(/\{query\}/g, 'test'))
		return null
	} catch {
		return 'invalidUrl'
	}
}
