import { writable, type Readable } from 'svelte/store'
import type { QueueItem, Track, UpNextEntry } from '../../types'
import { getStoredString, setStoredString } from '../../utils/storage'
import {
	isPlayablePick,
	libraryGroupKey,
	pickGroupKey,
	pickKey,
	type Pick,
} from './playable'

export {
	isLibraryPlayable,
	setLibraryPlayableFilter,
	type LibraryPick,
	type Pick,
} from './playable'

/**
 * Two-tier playback queue (library-only) — "what plays next / previous / what's up next".
 *
 *  - Context queue: the visible library list captured per session.
 *  - User queue: explicit items (FIFO, never reshuffled) — currently session-local for library.
 *
 * A unified play history powers "previous" across shuffle/sequential modes.
 */
export type RepeatMode = 'off' | 'track' | 'release' | 'context'

interface ContextItem {
	key: string
	groupKey: string
	pick: Pick
}

const HISTORY_CAP = 300

let contextItems: ContextItem[] = []
let contextIndexByKey = new Map<string, number>()
let contextGroupKeys = new Set<string>()
let userQueue: { entryId: string; pick: Pick }[] = []
let contextLookahead: Pick[] = []
let history: Pick[] = []
let historySource: Array<'user' | 'context'> = []
let historyPos = -1
let shufflePlayed = new Set<string>()
let shuffleEnabled = false
let repeatMode: RepeatMode = 'off'
let cur: Pick | null = null

let onQueueChanged: (() => void) | null = null

function displayContextDepth(): number {
	return repeatMode === 'track' ? 1 : 20
}

const upNextStore = writable<UpNextEntry[]>([])
const userQueueCountStore = writable(0)
const canAdvanceStore = writable(false)

export const upNext: Readable<UpNextEntry[]> = { subscribe: upNextStore.subscribe }
export const userQueueCount: Readable<number> = { subscribe: userQueueCountStore.subscribe }
export const canAdvance: Readable<boolean> = { subscribe: canAdvanceStore.subscribe }

/** Listening-log entry (kept for API compat; library history not persisted). */
export interface RecentPlay {
	releaseId: string
	trackIndex: number
	trackId?: string
	at: number
}

const recentlyPlayedStore = writable<RecentPlay[]>([])
export const recentlyPlayed: Readable<RecentPlay[]> = { subscribe: recentlyPlayedStore.subscribe }

export function clearRecentlyPlayed() {
	recentlyPlayedStore.set([])
}

function flattenLibrary(tracks: Track[]): ContextItem[] {
	return tracks.map((t) => ({ key: `l:${t.id}`, groupKey: libraryGroupKey(t), pick: { kind: 'library', track: t } }))
}

function installContext(items: ContextItem[]) {
	contextItems = items
	contextIndexByKey = new Map(items.map((it, i) => [it.key, i]))
	contextGroupKeys = new Set(items.map((it) => it.groupKey))
}

function sameTrackList(a: Track[], b: Track[]): boolean {
	if (a === b) return true
	if (a.length !== b.length) return false
	for (let i = 0; i < a.length; i++) {
		if (a[i].id !== b[i].id) return false
	}
	return true
}

let contextRaw: Track[] = []

let entrySeq = 0
function genEntryId(): string {
	entrySeq += 1
	return `q${Date.now().toString(36)}-${entrySeq}-${Math.random().toString(36).slice(2, 8)}`
}

function indexOfPick(p: Pick): number {
	return contextIndexByKey.get(pickKey(p)) ?? -1
}

function nextPlayableFrom(i: number, group?: string): number {
	for (let j = i + 1; j < contextItems.length; j++) {
		const it = contextItems[j]
		if (group !== undefined && it.groupKey !== group) continue
		if (isPlayablePick(it.pick)) return j
	}
	return -1
}

function prevPlayableFrom(i: number, group?: string): number {
	for (let j = Math.min(i, contextItems.length) - 1; j >= 0; j--) {
		const it = contextItems[j]
		if (group !== undefined && it.groupKey !== group) continue
		if (isPlayablePick(it.pick)) return j
	}
	return -1
}

function firstPlayable(group?: string): number {
	return nextPlayableFrom(-1, group)
}

function lastPlayable(group?: string): number {
	return prevPlayableFrom(contextItems.length, group)
}

function inContext(p: Pick): boolean {
	return contextGroupKeys.has(pickGroupKey(p))
}

function prevScope(): 'off' | 'release' | 'context' {
	return repeatMode === 'track' ? 'context' : repeatMode
}

function buildContextPool(exclude: Set<string>, onlyGroup?: string): Pick[] {
	const pool: Pick[] = []
	for (const it of contextItems) {
		if (onlyGroup !== undefined && it.groupKey !== onlyGroup) continue
		if (isPlayablePick(it.pick) && !exclude.has(it.key)) pool.push(it.pick)
	}
	return pool
}

function sequentialAfterNoWrap(from: Pick): Pick | null {
	const i = indexOfPick(from)
	if (i !== -1) {
		const j = nextPlayableFrom(i)
		return j === -1 ? null : contextItems[j].pick
	}
	return null
}

function sequentialAfterInRelease(from: Pick): Pick | null {
	const i = indexOfPick(from)
	if (i !== -1) {
		const g = contextItems[i].groupKey
		const j = nextPlayableFrom(i, g)
		if (j !== -1) return contextItems[j].pick
		const f = firstPlayable(g)
		return f === -1 ? null : contextItems[f].pick
	}
	return isPlayablePick(from) ? from : null
}

function lastContextHistoryPick(): Pick | null {
	for (let i = historyPos; i >= 0; i--) {
		if (inContext(history[i])) return history[i]
	}
	return null
}

function firstContextPick(): Pick | null {
	const j = firstPlayable()
	return j === -1 ? null : contextItems[j].pick
}

function contextSeed(): Pick | null {
	if (historyPos >= 0 && historySource[historyPos] === 'user') {
		for (let i = historyPos - 1; i >= 0; i--) {
			if (historySource[i] !== 'user') return history[i]
		}
	}
	return cur
}

function drawShuffle(scope: 'off' | 'release' | 'context', anchor?: Pick): Pick | null {
	const pool =
		scope === 'release' && anchor ? buildContextPool(shufflePlayed, pickGroupKey(anchor)) : buildContextPool(shufflePlayed)
	if (pool.length === 0) return null
	const choice = pool[Math.floor(Math.random() * pool.length)]
	shufflePlayed.add(pickKey(choice))
	return choice
}

function lookaheadFingerprint(): string {
	let anchor = ''
	if (repeatMode === 'track') {
		anchor = cur ? pickKey(cur) : ''
	} else if (repeatMode === 'release') {
		const seed = contextSeed()
		if (seed) anchor = pickGroupKey(seed)
	}
	return `${repeatMode}|${shuffleEnabled ? '1' : '0'}|${anchor}`
}
let committedFingerprint = ''

function extendLookahead(targetLen: number) {
	const fp = lookaheadFingerprint()
	if (fp !== committedFingerprint) {
		contextLookahead = []
		committedFingerprint = fp
	}
	const mode = repeatMode
	if (mode === 'track') {
		if (!cur || !isPlayablePick(cur)) return
		while (contextLookahead.length < targetLen) contextLookahead.push(cur)
		return
	}
	const scope = mode
	const seed = contextSeed()
	let guard = 0
	while (contextLookahead.length < targetLen) {
		if (guard++ > 1000) break
		const tail = contextLookahead.length > 0 ? contextLookahead[contextLookahead.length - 1] : seed
		if (!tail) break
		let next: Pick | null
		if (shuffleEnabled) {
			const anchor = seed ?? tail
			next = drawShuffle(scope, anchor)
			if (!next && scope !== 'off') {
				shufflePlayed = new Set([pickKey(tail)])
				next = drawShuffle(scope, anchor)
				if (!next && scope === 'release' && isPlayablePick(tail)) next = tail
			}
		} else if (scope === 'release') {
			next = sequentialAfterInRelease(tail)
		} else {
			next = sequentialAfterNoWrap(tail)
			if (!next) {
				if (!inContext(tail)) {
					const anchor = lastContextHistoryPick()
					next = anchor ? sequentialAfterNoWrap(anchor) : firstContextPick()
				}
				if (!next && scope === 'context') {
					const wrapped = firstContextPick()
					next = wrapped && pickKey(wrapped) === pickKey(tail) ? null : wrapped
				}
			}
		}
		if (!next) break
		contextLookahead.push(next)
	}
}

function takeContextNext(): Pick | null {
	extendLookahead(1)
	return contextLookahead.shift() ?? null
}

function pushHistory(pick: Pick, source: 'user' | 'context') {
	const last = history[history.length - 1]
	if (last && pickKey(last) === pickKey(pick)) {
		historyPos = history.length - 1
		return
	}
	history.push(pick)
	historySource.push(source)
	if (history.length > HISTORY_CAP) {
		history.splice(0, history.length - HISTORY_CAP)
		historySource.splice(0, historySource.length - HISTORY_CAP)
	}
	historyPos = history.length - 1
}

function upcomingPicks(depth: number): Array<{ pick: Pick; source: 'user' | 'context'; entryId?: string }> {
	const out: Array<{ pick: Pick; source: 'user' | 'context'; entryId?: string }> = []
	for (let i = historyPos + 1; i < history.length && out.length < depth; i++) {
		out.push({ pick: history[i], source: 'context' })
	}
	for (const e of userQueue) {
		if (out.length >= depth) break
		out.push({ pick: e.pick, source: 'user', entryId: e.entryId })
	}
	if (out.length < depth) {
		extendLookahead(depth - out.length)
		for (let i = 0; i < contextLookahead.length && out.length < depth; i++) {
			out.push({ pick: contextLookahead[i], source: 'context' })
		}
	}
	return out
}

function computeCanAdvance(): boolean {
	if (historyPos < history.length - 1) return true
	if (userQueue.length > 0) return true
	extendLookahead(1)
	return contextLookahead.length > 0
}

function refresh() {
	const replayCount = Math.max(0, history.length - 1 - historyPos)
	const depth = replayCount + userQueue.length + displayContextDepth()
	const entries = upcomingPicks(depth).map((u, i): UpNextEntry => {
		const key = u.entryId ?? `${pickKey(u.pick)}:${i}`
		return { key, source: u.source, kind: 'library', track: u.pick.track }
	})
	upNextStore.set(entries)
	userQueueCountStore.set(userQueue.length)
	canAdvanceStore.set(computeCanAdvance())
}

/** Register the handler player.ts uses to re-feed the iOS native window after a queue mutation. */
export function setQueueChangedHandler(handler: (() => void) | null) {
	onQueueChanged = handler
}

export function initShuffle(enabled: boolean) {
	shuffleEnabled = enabled
}

export function initRepeatMode(mode: RepeatMode) {
	repeatMode = mode
}

export function setRepeatMode(mode: RepeatMode) {
	if (repeatMode === mode) return
	repeatMode = mode
	contextLookahead = []
	shufflePlayed = shuffleEnabled && cur ? new Set([pickKey(cur)]) : new Set()
	refresh()
	onQueueChanged?.()
}

export function currentPick(): Pick | null {
	return cur
}

export function contextKindOf(): 'library' | null {
	return cur ? 'library' : null
}

function startSessionWith(pick: Pick, items: ContextItem[], raw: Track[]) {
	contextRaw = raw
	installContext(items)
	cur = pick
	history = [pick]
	historySource = ['context']
	historyPos = 0
	contextLookahead = []
	shufflePlayed = shuffleEnabled ? new Set([pickKey(pick)]) : new Set()
	refresh()
}

/** Begin a library session from a user-initiated play. */
export function startLibrarySession(track: Track, contextTracks: Track[], _opts?: { logPlay?: boolean }) {
	startSessionWith({ kind: 'library', track }, flattenLibrary(contextTracks), contextTracks)
}

/** Swap the library context list in place, keeping current track/history/user queue. */
export function updateLibraryContext(contextTracks: Track[]) {
	if (sameTrackList(contextRaw, contextTracks)) return
	contextRaw = contextTracks
	installContext(flattenLibrary(contextTracks))
	const before = contextLookahead.length
	contextLookahead = contextLookahead.flatMap((p) => {
		const i = contextIndexByKey.get(pickKey(p))
		return i !== undefined ? [contextItems[i].pick] : []
	})
	const filtered = contextLookahead.length
	refresh()
	if (filtered !== before || contextLookahead.length !== filtered) onQueueChanged?.()
}

export function setShuffle(enabled: boolean) {
	if (shuffleEnabled === enabled) return
	shuffleEnabled = enabled
	contextLookahead = []
	shufflePlayed = enabled && cur ? new Set([pickKey(cur)]) : new Set()
	refresh()
	onQueueChanged?.()
}

export function removeEntry(entryId: string) {
	const i = userQueue.findIndex((e) => e.entryId === entryId)
	if (i === -1) return
	userQueue.splice(i, 1)
	refresh()
	onQueueChanged?.()
}

export function moveEntry(entryId: string, toIndex: number) {
	const from = userQueue.findIndex((e) => e.entryId === entryId)
	if (from === -1) return
	const to = Math.max(0, Math.min(userQueue.length - 1, toIndex))
	if (from === to) return
	const [entry] = userQueue.splice(from, 1)
	userQueue.splice(to, 0, entry)
	refresh()
	onQueueChanged?.()
}

export function enqueueTrack(track: Track) {
	userQueue.push({ entryId: genEntryId(), pick: { kind: 'library', track } })
	refresh()
	onQueueChanged?.()
}

export function clearUserQueue() {
	if (userQueue.length === 0) return
	userQueue = []
	refresh()
	onQueueChanged?.()
}

export function advanceNext(): Pick | null {
	if (historyPos < history.length - 1) {
		historyPos++
		cur = history[historyPos]
		refresh()
		return cur
	}
	let pick: Pick | null
	let source: 'user' | 'context'
	if (userQueue.length > 0) {
		const entry = userQueue.shift()!
		pick = entry.pick
		source = 'user'
	} else {
		pick = takeContextNext()
		source = 'context'
	}
	if (!pick) {
		refresh()
		return null
	}
	pushHistory(pick, source)
	cur = pick
	refresh()
	return pick
}

function sequentialPrevOf(from: Pick): Pick | null {
	const scope = prevScope()
	const i = indexOfPick(from)
	if (i !== -1) {
		if (scope === 'release') {
			const g = contextItems[i].groupKey
			const j = prevPlayableFrom(i, g)
			if (j !== -1) return contextItems[j].pick
			const l = lastPlayable(g)
			if (l === -1 || l === i) return null
			return contextItems[l].pick
		}
		const j = prevPlayableFrom(i)
		if (j !== -1) return contextItems[j].pick
		if (scope === 'off') return null
		const l = lastPlayable()
		return l === -1 ? null : contextItems[l].pick
	}
	return null
}

export function advancePrev(): Pick | null {
	if (historyPos > 0) {
		historyPos--
		cur = history[historyPos]
		refresh()
		return cur
	}
	if (shuffleEnabled || !cur) return null
	const prev = sequentialPrevOf(cur)
	if (!prev) return null
	history.unshift(prev)
	historySource.unshift('context')
	historyPos = 0
	cur = prev
	refresh()
	return prev
}

export function peekUpcoming(depth: number): Pick[] {
	return upcomingPicks(Math.max(0, depth)).map((u) => u.pick)
}

export function peekPrevious(): Pick | null {
	if (historyPos > 0) return history[historyPos - 1]
	if (shuffleEnabled || !cur) return null
	return sequentialPrevOf(cur)
}

export function hasUserQueueAhead(): boolean {
	return userQueue.length > 0
}

export function userQueueLength(): number {
	return userQueue.length
}

export function clearAll() {
	contextRaw = []
	contextItems = []
	contextIndexByKey = new Map()
	contextGroupKeys = new Set()
	contextLookahead = []
	committedFingerprint = ''
	userQueue = []
	history = []
	historySource = []
	historyPos = -1
	shufflePlayed = new Set()
	cur = null
	refresh()
}

/** No-op: library queue is not persisted. Kept for API compat. */
export async function hydrate(): Promise<void> {
	return
}
