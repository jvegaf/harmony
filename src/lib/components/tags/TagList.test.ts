import { render } from '@testing-library/svelte'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Tag, TagCategory } from '$shared/types'
import { DRAG_THRESHOLD } from '$shared/utils/drag'

const mocks = vi.hoisted(() => ({
	startTagDrag: vi.fn(),
}))

vi.mock('$shared/i18n', async () => {
	const { readable } = await import('svelte/store')
	return { translate: readable((key: string) => key) }
})

vi.mock('$lib/stores', async () => {
	const { readable } = await import('svelte/store')
	return {
		dragStore: { startTagDrag: mocks.startTagDrag },
		isDraggingTag: readable(false),
		hoveredDropTarget: readable(null),
	}
})

import TagList from './TagList.svelte'

const tag: Tag = {
	id: 'tag-1',
	category_id: 'category-1',
	name: 'Techno',
	color: null,
	sort_order: 0,
}

const categories: TagCategory[] = [
	{ id: 'category-1', name: 'Genre', color: null, sort_order: 0, tags: [tag] },
]

// jsdom has no PointerEvent; the TagList handlers only read button/clientX/clientY.
function pointer(type: 'pointerdown' | 'pointermove' | 'pointerup', x: number, y: number) {
	return new MouseEvent(type, { bubbles: true, button: 0, clientX: x, clientY: y })
}

function renderChip(onTagClick: () => void) {
	const { container } = render(TagList, { props: { categories, onTagClick } })
	const chip = container.querySelector<HTMLElement>('[data-tag]')
	if (!chip) throw new Error('interactive tag chip was not rendered')
	return chip
}

describe('TagList tag drag gesture', () => {
	beforeEach(() => {
		mocks.startTagDrag.mockClear()
	})

	it('treats a pointerdown and pointerup without movement as a click', () => {
		const onTagClick = vi.fn()
		const chip = renderChip(onTagClick)

		chip.dispatchEvent(pointer('pointerdown', 10, 10))
		chip.dispatchEvent(pointer('pointerup', 10, 10))
		chip.dispatchEvent(new MouseEvent('click', { bubbles: true }))

		expect(onTagClick).toHaveBeenCalledTimes(1)
		expect(onTagClick).toHaveBeenCalledWith(tag.id)
		expect(mocks.startTagDrag).not.toHaveBeenCalled()
	})

	it('suppresses the click after a pointermove past the drag threshold', () => {
		const onTagClick = vi.fn()
		const chip = renderChip(onTagClick)

		chip.dispatchEvent(pointer('pointerdown', 10, 10))
		chip.dispatchEvent(pointer('pointermove', 10 + DRAG_THRESHOLD, 10))
		chip.dispatchEvent(pointer('pointerup', 10 + DRAG_THRESHOLD, 10))
		chip.dispatchEvent(new MouseEvent('click', { bubbles: true }))

		expect(mocks.startTagDrag).toHaveBeenCalledWith(
			tag.id,
			'category-1',
			10 + DRAG_THRESHOLD,
			10,
		)
		expect(onTagClick).not.toHaveBeenCalled()
	})

	it('does not start a drag below the threshold and still clicks', () => {
		const onTagClick = vi.fn()
		const chip = renderChip(onTagClick)

		chip.dispatchEvent(pointer('pointerdown', 10, 10))
		chip.dispatchEvent(pointer('pointermove', 10 + DRAG_THRESHOLD - 1, 10))
		chip.dispatchEvent(pointer('pointerup', 10 + DRAG_THRESHOLD - 1, 10))
		chip.dispatchEvent(new MouseEvent('click', { bubbles: true }))

		expect(mocks.startTagDrag).not.toHaveBeenCalled()
		expect(onTagClick).toHaveBeenCalledTimes(1)
		expect(onTagClick).toHaveBeenCalledWith(tag.id)
	})
})
