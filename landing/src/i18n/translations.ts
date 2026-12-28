export type Lang = 'en' | 'es'

// Shell keys for T1; T2/T3 extend this dictionary with the navbar/hero/features/download/footer
// sections. Every EN key must have an ES counterpart (parity is guarded by the T4 node test).
export const translations = {
	en: {
		meta: {
			title: 'Harmony — Music Manager for Old-School DJs',
			description:
				'Harmony is a free, open-source desktop music manager for Windows and Linux. Organize your collection, edit tags, find duplicates and sync with Traktor — fully offline.',
		},
		placeholder: 'Landing page coming soon.',
	},
	es: {
		meta: {
			title: 'Harmony — Gestor de música para DJs de toda la vida',
			description:
				'Harmony es un gestor de música de escritorio gratuito y de código abierto para Windows y Linux. Organiza tu colección, edita etiquetas, encuentra duplicados y sincroniza con Traktor — totalmente sin conexión.',
		},
		placeholder: 'Landing page próximamente.',
	},
} as const

export type Translations = typeof translations.en
