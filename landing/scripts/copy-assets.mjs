// Regenerates landing/public/assets/ from landing/assets/, the only tracked copy of the
// screenshots (odd/tasks/harmony-landing-page.md S18, review R2-003; stale-file fix S24,
// review R2-001/R3-001). Wired as the predev and prebuild hooks in landing/package.json,
// so `pnpm run dev` and `pnpm run build` always serve the current images. The generated
// target is removed entirely before copying, so it always mirrors landing/assets/ exactly
// and stale files cannot survive. Deterministic (sorted file list), idempotent, and it
// prints every file it copies.
import { copyFile, mkdir, readdir, rm } from 'node:fs/promises'
import { existsSync } from 'node:fs'
import { dirname, join, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

const scriptsDir = dirname(fileURLToPath(import.meta.url)) // landing/scripts
const landingDir = dirname(scriptsDir) // landing
const sourceDir = join(landingDir, 'assets')
const publicDir = join(landingDir, 'public')
const targetDir = join(publicDir, 'assets')

// Guard for the removal below (S24): the target is resolved from this script's own
// location, never from cwd, and must sit inside landing/public/ or the script aborts.
const resolvedTarget = resolve(targetDir)
if (!resolvedTarget.startsWith(resolve(publicDir) + sep)) {
	throw new Error(`refusing to remove ${resolvedTarget}: not inside ${publicDir}`)
}

const images = (await readdir(sourceDir)).filter((name) => name.endsWith('.png')).sort()

if (images.length === 0) {
	throw new Error(`no PNG screenshots found in ${sourceDir}`)
}

// Count what is about to be deleted so the log reports removed stale files (S24).
const countFiles = async (dir) => {
	let total = 0
	for (const entry of await readdir(dir, { withFileTypes: true })) {
		total += entry.isDirectory() ? await countFiles(join(dir, entry.name)) : 1
	}
	return total
}

if (existsSync(targetDir)) {
	const removed = await countFiles(targetDir)
	await rm(targetDir, { recursive: true, force: true })
	if (removed > 0) {
		console.log(`removed ${removed} file(s) from public/assets before regenerating`)
	}
}

await mkdir(targetDir, { recursive: true })
for (const name of images) {
	await copyFile(join(sourceDir, name), join(targetDir, name))
	console.log(`assets/${name} -> public/assets/${name}`)
}
console.log(`synced ${images.length} screenshot(s) from landing/assets to landing/public/assets`)
