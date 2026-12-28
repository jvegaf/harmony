export type Lang = 'en' | 'es'

// Keys for the navbar/hero/features/download/footer sections. Every EN key must
// have an ES counterpart (parity is guarded by the T4 node test).
export const translations = {
	en: {
		meta: {
			title: 'Harmony — Music Manager for Old-School DJs',
			description:
				'Harmony is a free, open-source desktop music manager for Windows and Linux. Organize your collection, edit tags, find duplicates and sync with Traktor — fully offline.',
		},
		nav: {
			nav_label: 'Main',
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
			alt_icon: 'Harmony app icon',
			alt_screenshot: 'Harmony main window: sidebar with playlists, track library grid and waveform player',
		},
		features: {
			section_label: 'Key features',
			bands: {
				traktor_sync: {
					title: 'Traktor sync, both ways',
					body: 'Bidirectional NML sync keeps tracks, hot cues, loops and playlist hierarchies in step between Harmony and Traktor. Preview every change before applying it, and choose a merge strategy when the two libraries disagree.',
					alt: 'Harmony library with playlists in the sidebar, the track grid and the waveform player, kept in sync with Traktor',
				},
				duplicate_finder: {
					title: 'Find duplicates before they find you',
					body: 'Fuzzy matching spots near-identical tracks even when titles or tags differ. Compare waveforms side by side, take the suggested keep, then bulk-delete the rest in one pass.',
					alt: 'Duplicate finder showing two copies of the same track with side-by-side waveforms for comparison',
				},
				tagging: {
					title: 'Tag your library in one click',
					body: 'Tag search proposes match candidates with confidence scores and pulls cover art, BPM, key and label for you. Review the suggestion and confirm — batch tagging handles the whole selection.',
					alt: 'Track info editor with metadata fields, cover art and filename-to-tag extraction',
				},
				beatport_recommendations: {
					title: 'Beatport recommendations',
					body: 'Find similar tracks on Beatport from the ones already in your crate, and open them straight from the app — no hopping between browser tabs mid-prep.',
					alt: 'Recommendations panel showing similar tracks from Beatport for a selected track',
				},
				smart_playlists: {
					title: 'Smart playlists',
					body: 'Build a playlist from rules: combine conditions on text, numbers, dates or tags, match all or any of them, and cap the result with a limit — it lives in the sidebar like any other playlist.',
					alt: 'Smart playlist rules editor with conditions and an optional track limit',
				},
			},
			strip: {
				title: 'Also in the app',
				pills: [
					'High-performance library grid',
					'Waveform player',
					'Star ratings',
					'Ctrl+K search',
					'BPM / key analysis',
					'M3U export',
					'Keyboard set prep (K keep / D skip)',
					'Built-in updater',
					'15 languages',
				],
			},
		},
		download: {
			title: 'Download Harmony',
			platforms: 'Windows · Linux',
			proof: 'Free, MIT licensed, offline — no cloud, no subscriptions.',
			latest_release: 'Latest release',
			cta: 'Download for Windows or Linux',
		},
		footer: {
			license: 'Harmony — open source under the MIT license.',
			back_to_top: 'Back to top',
		},
	},
	es: {
		meta: {
			title: 'Harmony — Gestor de música para DJs de toda la vida',
			description:
				'Harmony es un gestor de música de escritorio gratuito y de código abierto para Windows y Linux. Organiza tu colección, edita etiquetas, encuentra duplicados y sincroniza con Traktor — totalmente sin conexión.',
		},
		nav: {
			nav_label: 'Menú principal',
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
			alt_icon: 'Icono de la app Harmony',
			alt_screenshot:
				'Ventana principal de Harmony: barra lateral con playlists, grilla de la biblioteca de tracks y reproductor de forma de onda',
		},
		features: {
			section_label: 'Funciones',
			bands: {
				traktor_sync: {
					title: 'Sincronización con Traktor, en ambos sentidos',
					body: 'La sincronización NML bidireccional mantiene tracks, hot cues, loops y jerarquías de playlists en sintonía entre Harmony y Traktor. Vista previa de cada cambio antes de aplicarlo y estrategia de fusión cuando las dos bibliotecas difieren.',
					alt: 'Biblioteca de Harmony con las playlists en la barra lateral, la grilla de tracks y el reproductor de forma de onda, en sincronía con Traktor',
				},
				duplicate_finder: {
					title: 'Encontrá los duplicados antes que ellos',
					body: 'La coincidencia difusa detecta tracks casi idénticos aunque cambien el título o las etiquetas. Compará las formas de onda lado a lado, aceptá el sugerido y borrá el resto en una sola pasada.',
					alt: 'Buscador de duplicados mostrando dos copias del mismo track con formas de onda lado a lado para comparar',
				},
				tagging: {
					title: 'Etiquetá tu biblioteca en un clic',
					body: 'La búsqueda por etiquetas propone coincidencias con puntajes de confianza y trae carátula, BPM, tono y sello. Revisá la sugerencia y confirmá: el etiquetado por lote procesa toda la selección.',
					alt: 'Editor de info de track con campos de metadatos, carátula y extracción de nombre de archivo a etiquetas',
				},
				beatport_recommendations: {
					title: 'Recomendaciones de Beatport',
					body: 'Encuentra tracks similares en Beatport a partir de los que ya tienes en tu colección y ábrelos desde la propia app, sin saltar entre pestañas del navegador.',
					alt: 'Panel de recomendaciones con tracks similares de Beatport para un track seleccionado',
				},
				smart_playlists: {
					title: 'Playlists inteligentes',
					body: 'Crea una playlist a partir de reglas: combina condiciones de texto, números, fechas o etiquetas, elige que coincidan todas o cualquiera y limita el resultado con un máximo; vive en la barra lateral como cualquier otra playlist.',
					alt: 'Editor de reglas de una playlist inteligente con condiciones y un límite opcional de tracks',
				},
			},
			strip: {
				title: 'También en la app',
				pills: [
					'Grilla de biblioteca de alto rendimiento',
					'Reproductor con forma de onda',
					'Estrellas de valoración',
					'Ctrl+K búsqueda',
					'Análisis de BPM y tono',
					'Exportación M3U',
					'Preparación de sets con teclado (K mantener / D saltar)',
					'Actualizador integrado',
					'15 idiomas',
				],
			},
		},
		download: {
			title: 'Descargá Harmony',
			platforms: 'Windows · Linux',
			proof: 'Gratis, licencia MIT, sin conexión — sin nube, sin suscripciones.',
			latest_release: 'Última versión',
			cta: 'Descargar para Windows o Linux',
		},
		footer: {
			license: 'Harmony — código abierto bajo licencia MIT.',
			back_to_top: 'Volver arriba',
		},
	},
} as const

export type Translations = typeof translations.en
