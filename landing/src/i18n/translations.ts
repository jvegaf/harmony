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
		nav: {
			features: 'Features',
			screenshots: 'Screenshots',
			download: 'Download',
		},
		hero: {
			tagline: 'Music Manager for Old-School DJs',
			description:
				'Harmony is a powerful desktop music manager built for DJs who love their craft. Organize your collection, auto-tag tracks, detect duplicates, and stay in sync with Traktor — all from one fast, keyboard-friendly app.',
			cta_download: 'Download',
			cta_github: 'View on GitHub',
		},
	},
	es: {
		meta: {
			title: 'Harmony — Gestor de música para DJs de toda la vida',
			description:
				'Harmony es un gestor de música de escritorio gratuito y de código abierto para Windows y Linux. Organiza tu colección, edita etiquetas, encuentra duplicados y sincroniza con Traktor — totalmente sin conexión.',
		},
		placeholder: 'Landing page próximamente.',
		nav: {
			features: 'Funciones',
			screenshots: 'Capturas',
			download: 'Descarga',
		},
		hero: {
			tagline: 'Gestor de música para DJs de toda la vida',
			description:
				'Harmony es un potente gestor de música para escritorio diseñado para DJs que aman su trabajo. Organiza tu colección, etiqueta tracks automáticamente, detecta duplicados y mantén la sincronía con Traktor — todo desde una app rápida y accesible desde el teclado.',
			cta_download: 'Descargar',
			cta_github: 'Ver en GitHub',
		},
	},
} as const

export type Translations = typeof translations.en
