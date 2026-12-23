// Dragging a map that is on no page onto a page (epic 32 story 4b). Pointer events only; the
// row under the pointer is found by its page's `data-drop-page` block.

import { type MouseEvent, type PointerEvent, useRef, useState } from 'react';

/** How far the pointer moves before a press is a drag and not a click. */
const SLOP = 4;

export interface DragHandlers {
  onPointerDown: (e: PointerEvent<HTMLElement>) => void;
  onPointerMove: (e: PointerEvent<HTMLElement>) => void;
  onPointerUp: (e: PointerEvent<HTMLElement>) => void;
  onPointerCancel: () => void;
  onClickCapture: (e: MouseEvent) => void;
}

interface Press {
  map: string;
  x: number;
  y: number;
  dragging: boolean;
}

const pageUnder = (e: PointerEvent): string | null =>
  document
    .elementFromPoint(e.clientX, e.clientY)
    ?.closest('[data-drop-page]')
    ?.getAttribute('data-drop-page') ?? null;

export function usePageDrag(onDrop: (map: string, page: string) => void) {
  const press = useRef<Press | null>(null);
  // the click that ends a drag selects nothing
  const dragged = useRef(false);
  const [over, setOver] = useState<string | null>(null);
  const end = () => {
    press.current = null;
    setOver(null);
  };
  const handlers = (map: string): DragHandlers => ({
    onPointerDown: (e) => {
      dragged.current = false;
      // a ctrl-click is the context menu's; the row's own buttons keep their presses
      if (e.button !== 0 || e.ctrlKey || (e.target as Element).closest('button, input')) return;
      press.current = { map, x: e.clientX, y: e.clientY, dragging: false };
    },
    onPointerMove: (e) => {
      const p = press.current;
      if (!p) return;
      if (!p.dragging) {
        if (Math.hypot(e.clientX - p.x, e.clientY - p.y) < SLOP) return;
        p.dragging = true;
        dragged.current = true;
        e.currentTarget.setPointerCapture?.(e.pointerId);
      }
      setOver(pageUnder(e));
    },
    onPointerUp: (e) => {
      const p = press.current;
      const page = p?.dragging ? pageUnder(e) : null;
      end();
      if (p && page) onDrop(p.map, page);
    },
    onPointerCancel: end,
    onClickCapture: (e) => {
      if (!dragged.current) return;
      dragged.current = false;
      e.stopPropagation();
    },
  });
  return { over, handlers };
}
