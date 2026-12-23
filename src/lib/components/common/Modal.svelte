<script lang="ts">
	import type { Snippet } from 'svelte'
	import { scale } from 'svelte/transition'
	import Text from './Text.svelte'

	type Props = {
		open: boolean
		title?: string
		size?: 'sm' | 'md' | 'lg' | 'xl' | '2xl' | '3xl' | 'settings'
		flush?: boolean
		onClose: () => void
		onSubmit?: () => void
		children: Snippet
		footer?: Snippet
	}

	let { open, title, size = 'sm', flush = false, onClose, onSubmit, children, footer }: Props = $props()

	const sizeClasses: Record<string, string> = {
		sm: 'max-w-sm',
		md: 'max-w-md',
		lg: 'max-w-xl',
		xl: 'max-w-2xl',
		// Room for the Settings sidebar plus tab content.
		settings: 'max-w-5xl',
		// Wide enough for five 208px candidate cards plus the skip button.
		'2xl': 'max-w-7xl',
		// Near-full-viewport width for data-dense replica screens (Beatport recommendations).
		'3xl': 'max-w-[90vw]',
	}

	let dialogEl: HTMLDialogElement | undefined = $state()
	let visible = $state(false)
	let mousedownTarget: EventTarget | null = $state(null)

	// Open dialog when open becomes true
	$effect(() => {
		if (!dialogEl) return
		if (open) {
			visible = true
			dialogEl.showModal()
		} else if (visible) {
			visible = false
		}
	})

	// Handle transition end to close dialog
	function handleOutroEnd() {
		dialogEl?.close()
		visible = false
	}

	const FOCUSABLE_SELECTOR =
		'input:not([disabled]):not([tabindex="-1"]), button:not([disabled]):not([tabindex="-1"]), select:not([disabled]):not([tabindex="-1"]), textarea:not([disabled]):not([tabindex="-1"]), [tabindex]:not([tabindex="-1"]):not([disabled])'

	function handleKeydown(e: KeyboardEvent) {
		if (e.key === 'Escape') {
			e.stopPropagation()
			e.preventDefault()
			onClose()
		} else if (e.key === 'Enter' && onSubmit) {
			const target = e.target as HTMLElement
			if (target.tagName !== 'TEXTAREA' && target.tagName !== 'BUTTON') {
				e.stopPropagation()
				e.preventDefault()
				onSubmit()
			}
		} else if (e.key === 'Tab') {
			trapFocus(e)
		}
	}

	function trapFocus(e: KeyboardEvent) {
		if (!dialogEl) return
		const focusable = [...dialogEl.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)]
		if (focusable.length === 0) return

		const active = document.activeElement as HTMLElement
		const currentIndex = focusable.indexOf(active)

		let nextIndex: number
		if (e.shiftKey) {
			nextIndex = currentIndex <= 0 ? focusable.length - 1 : currentIndex - 1
		} else {
			nextIndex = currentIndex >= focusable.length - 1 ? 0 : currentIndex + 1
		}

		e.preventDefault()
		focusable[nextIndex].focus()
	}

	function handleBackdropMousedown(e: MouseEvent) {
		mousedownTarget = e.target
	}

	function handleBackdropClick(e: MouseEvent) {
		if (e.target === dialogEl && mousedownTarget === dialogEl) {
			onClose()
		}
	}
</script>

<dialog
	bind:this={dialogEl}
	class="fixed inset-0 m-0 h-full max-h-none w-full max-w-none bg-transparent p-0 backdrop:bg-black/60"
	onkeydown={handleKeydown}
	onmousedown={handleBackdropMousedown}
	onclick={handleBackdropClick}
>
	{#if visible}
		<div
			class="fixed top-1/2 left-1/2 flex max-h-[85vh] w-full {sizeClasses[size] ??
				'max-w-md'} -translate-x-1/2 -translate-y-1/2 flex-col overflow-hidden rounded-lg border border-stroke bg-surface-1 text-text-primary shadow-xl"
			transition:scale={{ start: 0.95, duration: 200 }}
			onoutroend={handleOutroEnd}
		>
			{#if title}
				<div class="border-b border-stroke-subtle px-4 py-3">
					<Text variant="header-1" weight="medium">{title}</Text>
				</div>
			{/if}

			<div class="min-h-0 {flush ? '' : 'overflow-y-auto px-4 py-4'}">
				{@render children()}
			</div>

			{#if footer}
				<div class="flex justify-end gap-2 border-t border-stroke-subtle px-4 py-3">
					{@render footer()}
				</div>
			{/if}
		</div>
	{/if}
</dialog>
