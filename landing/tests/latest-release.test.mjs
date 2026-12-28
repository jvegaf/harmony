// Resolver guards for the latest-release lookup (odd/tasks/harmony-landing-page.md S26).
// Run with: node --test tests/latest-release.test.mjs (or pnpm test from landing/).
// Node's native TypeScript type stripping imports the .ts module directly; no loader or
// extra dependency is involved. The fetch implementation and the timeout are injected,
// so no network access is needed here.
import test from 'node:test'
import assert from 'node:assert/strict'
import { parseRelease, fetchLatestRelease } from '../src/lib/latest-release.ts'

const RELEASES_LATEST_URL = 'https://api.github.com/repos/jvegaf/harmony/releases/latest'

test('parseRelease reads tag_name and html_url, normalising the version to a leading v', () => {
	const url = 'https://github.com/jvegaf/harmony/releases/tag/v1.2.3'
	assert.deepStrictEqual(parseRelease({ tag_name: '1.2.3', html_url: url }), { version: 'v1.2.3', url })
	assert.deepStrictEqual(parseRelease({ tag_name: 'v1.2.3', html_url: url }), { version: 'v1.2.3', url })
	assert.deepStrictEqual(parseRelease({ tag_name: 'v10.0.0', html_url: 'https://example.com/release' }), {
		version: 'v10.0.0',
		url: 'https://example.com/release',
	})
})

test('parseRelease returns null for malformed payloads', () => {
	const url = 'https://github.com/jvegaf/harmony/releases/tag/v1.2.3'
	const malformed = [
		null,
		undefined,
		'v1.2.3',
		42,
		[],
		{},
		{ tag_name: '', html_url: url },
		{ tag_name: 'v1.2.3', html_url: '' },
		{ html_url: url },
		{ tag_name: 'v1.2.3' },
		{ tag_name: null, html_url: url },
		{ tag_name: 'v1.2.3', html_url: 7 },
	]
	for (const payload of malformed) {
		assert.equal(parseRelease(payload), null, `expected null for ${JSON.stringify(payload) ?? String(payload)}`)
	}
})

test('fetchLatestRelease never throws: a rejecting fetch resolves to null', async () => {
	const result = await fetchLatestRelease({
		fetch: () => Promise.reject(new Error('network down')),
		timeoutMs: 50,
	})
	assert.equal(result, null)
})

test('fetchLatestRelease returns null on non-2xx statuses, including 429', async () => {
	for (const status of [404, 429, 500]) {
		const result = await fetchLatestRelease({
			fetch: async () => ({ ok: false, status }),
			timeoutMs: 50,
		})
		assert.equal(result, null, `expected null for status ${status}`)
	}
})

test('fetchLatestRelease returns null when the response body is not valid JSON', async () => {
	// A real fetch rejects response.json() on a malformed body; the resolver must not throw.
	const result = await fetchLatestRelease({
		fetch: async () => ({
			ok: true,
			json: async () => {
				throw new SyntaxError('Unexpected token < in JSON at position 0')
			},
		}),
		timeoutMs: 50,
	})
	assert.equal(result, null)
})

test('fetchLatestRelease requests the releases/latest endpoint and parses a valid payload', async () => {
	const payload = { tag_name: 'v3.1.4', html_url: 'https://github.com/jvegaf/harmony/releases/tag/v3.1.4' }
	let seenUrl
	let seenInit
	const result = await fetchLatestRelease({
		fetch: async (url, init) => {
			seenUrl = url
			seenInit = init
			return { ok: true, json: async () => payload }
		},
		timeoutMs: 50,
	})
	assert.equal(seenUrl, RELEASES_LATEST_URL)
	assert.equal(seenInit?.headers?.Accept, 'application/vnd.github+json')
	assert.ok(seenInit?.signal instanceof AbortSignal, 'the request must carry an AbortSignal timeout')
	assert.deepStrictEqual(result, { version: 'v3.1.4', url: payload.html_url })
})