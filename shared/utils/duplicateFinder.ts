/**
 * Path shown for a duplicate track row: the stored collection-relative path when present,
 * otherwise the absolute path with the collection root removed, otherwise the absolute path.
 *
 * The row keeps the absolute path in its tooltip, so this only affects the visible label.
 */
export function getDuplicateTrackDisplayPath(
	filePath: string,
	relativePath: string | null,
	collectionRoot: string | null
): string {
	if (relativePath && relativePath.trim().length > 0) return relativePath
	if (!collectionRoot) return filePath

	// Compare path segments, not raw strings: roots may carry trailing separators and files may
	// use either separator (a Windows library can be read on both kinds of host).
	const segments = (path: string) => path.split(/[\\/]+/).filter((segment) => segment.length > 0)
	const fileSegments = segments(filePath)
	const rootSegments = segments(collectionRoot)

	if (rootSegments.length === 0 || fileSegments.length <= rootSegments.length) return filePath
	if (!rootSegments.every((segment, index) => segment === fileSegments[index])) return filePath

	return fileSegments.slice(rootSegments.length).join(filePath.includes('\\') ? '\\' : '/')
}
