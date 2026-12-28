// Latest-release resolver for the landing build (odd/tasks/harmony-landing-page.md S26).
// Plain TypeScript, no dependencies: the node test imports it through Node's native type
// stripping and the Astro build imports it from Download.astro frontmatter, so the version
// is baked in at build time only and the page stays fully static.

const RELEASES_LATEST_URL = 'https://api.github.com/repos/jvegaf/harmony/releases/latest'
const DEFAULT_TIMEOUT_MS = 5000

export interface LatestRelease {
	version: string
	url: string
}

export interface FetchLatestReleaseOptions {
	// Injectable for tests: a fetch-compatible implementation and the timeout in ms.
	fetch?: typeof fetch
	timeoutMs?: number
}

// Pure parser for a GitHub releases/latest payload: reads tag_name and html_url,
// normalises the version to a leading v, and returns null for anything malformed.
export function parseRelease(payload: unknown): LatestRelease | null {
	if (payload === null || typeof payload !== 'object') return null
	const { tag_name: tag, html_url: url } = payload as Record<string, unknown>
	if (typeof tag !== 'string' || typeof url !== 'string') return null
	const trimmedTag = tag.trim()
	const trimmedUrl = url.trim()
	if (trimmedTag.length === 0 || trimmedUrl.length === 0) return null
	return {
		version: trimmedTag.startsWith('v') ? trimmedTag : `v${trimmedTag}`,
		url: trimmedUrl,
	}
}

// GETs the latest release and parses it; returns null on any failure (non-2xx incl. 429,
// network error, timeout, bad JSON) and never throws, so a failed lookup only means the
// page renders without the version line.
export async function fetchLatestRelease(options: FetchLatestReleaseOptions = {}): Promise<LatestRelease | null> {
	const fetchImpl = options.fetch ?? fetch
	const timeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS
	try {
		const response = await fetchImpl(RELEASES_LATEST_URL, {
			headers: { Accept: 'application/vnd.github+json' },
			signal: AbortSignal.timeout(timeoutMs),
		})
		if (!response.ok) return null
		return parseRelease(await response.json())
	} catch {
		return null
	}
}
