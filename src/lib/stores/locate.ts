import { writable, derived } from 'svelte/store'

interface LocateState {
	pendingTrackId: string | null
}

const initialState: LocateState = {
	pendingTrackId: null,
}

const { subscribe, set, update } = writable<LocateState>(initialState)

export const locateStore = {
	subscribe,
	scrollToTrack(id: string) {
		update((s) => ({ ...s, pendingTrackId: id }))
	},
	clear() {
		set(initialState)
	},
}

export const pendingScrollTrackId = derived(locateStore, ($s) => $s.pendingTrackId)
