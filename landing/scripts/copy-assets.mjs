// Regenerates landing/public/assets/ from landing/assets/, the only tracked copy of the
// screenshots (odd/tasks/harmony-landing-page.md S18, review R2-003). Wired as the predev
// and prebuild hooks in landing/package.json, so `pnpm run dev` and `pnpm run build`
// always serve the current images. Deterministic (sorted file list), idempotent, and it
// prints every file it copies.
import { copyFile, mkdir, readdir } from 'node:fs/promises'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const scriptsDir = dirname(fileURLToPath(import.meta.url)) // landing/scripts
const landingDir = dirname(scriptsDir) // landing
const sourceDir = join(landingDir, 'assets')
const targetDir = join(landingDir, 'public', 'assets')

const images = (await readdir(sourceDir)).filter((name) => name.endsWith('.png')).sort()

if (images.length === 0) {
	throw new Error(`no PNG screenshots found in ${sourceDir}`)
}

await mkdir(targetDir, { recursive: true })
for (const name of images) {
	await copyFile(join(sourceDir, name), join(targetDir, name))
	console.log(`assets/${name} -> public/assets/${name}`)
}
console.log(`synced ${images.length} screenshot(s) from landing/assets to landing/public/assets`)
