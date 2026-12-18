// Preview media session removed.
// Kept as a no-op stub to avoid dangling imports.
type Cleanup = () => void

export function startWebMediaSession(): Cleanup {
	return () => {}
}
