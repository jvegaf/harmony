/**
 * Compute the new rating when a star is clicked in a rating widget.
 * Clicking the star that matches the current rating clears it back to 0;
 * clicking any other star selects that star's value.
 */
export function nextRatingSelection(current: number, star: number): number {
	return current === star ? 0 : star
}

/**
 * Whether at least one of the selected tracks still has a rating to clear.
 * Unrated is stored as 0; null/undefined are treated as unrated as well.
 */
export function hasRatingToClear(tracks: ReadonlyArray<{ rating: number | null | undefined }>): boolean {
	return tracks.some((track) => track.rating != null && track.rating !== 0)
}
