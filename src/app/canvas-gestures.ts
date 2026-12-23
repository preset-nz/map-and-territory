// Pointer gestures on the canvas's wrapper: hit testing, scroll pan, zoom, the held-key pan and
// the events handed to the active tool.
import { paperView } from '@/render/geometry';
import type { SceneFrame } from '@/render/types';
import { hitTest, type PointerHit } from './scene/pointer';
import { pointerHex } from './tools/tools';
import { camera } from './view/camera';

export type PointerKind = 'down' | 'move' | 'up' | 'cancel';

/** A pointer event on the paper, for the active tool: the hit and the frame it was tested on. */
export type OnPointer = (
  kind: PointerKind,
  hit: PointerHit | null,
  frame: SceneFrame,
  e: PointerEvent,
) => void;

/**
 * Listens on `wrap`, hit-testing against the frame on screen; returns the clean-up. `handler` is
 * read at each event, so a new one needs no re-attach.
 */
export function attachGestures(
  wrap: HTMLElement,
  frame: () => SceneFrame | null,
  handler: () => OnPointer | undefined,
): () => void {
  // Space held pans by dragging: the one held-gesture key (CLAUDE.md), so a stroke can pan
  let spaceHeld = false;
  let panFrom: { x: number; y: number } | null = null;
  const typing = (t: EventTarget | null) =>
    t instanceof HTMLElement &&
    (t.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName));
  const onKey = (down: boolean) => (e: KeyboardEvent) => {
    if (e.code !== 'Space' || typing(e.target)) return;
    spaceHeld = down;
    wrap.style.cursor = down ? 'grab' : '';
    if (!down) panFrom = null;
  };
  const keydown = onKey(true);
  const keyup = onKey(false);
  window.addEventListener('keydown', keydown);
  window.addEventListener('keyup', keyup);

  const viewOf = (f: SceneFrame) => paperView(f.size, f.paper.size);
  const pointer = (kind: PointerKind) => (e: PointerEvent) => {
    const lastFrame = frame();
    if (!lastFrame) return;
    const box = wrap.getBoundingClientRect();
    const x = e.clientX - box.left;
    const y = e.clientY - box.top;
    if (kind === 'down' && spaceHeld) {
      panFrom = { x, y };
      wrap.setPointerCapture(e.pointerId);
      return;
    }
    if (panFrom) {
      if (kind === 'move') {
        camera.pan(viewOf(lastFrame), panFrom.x - x, panFrom.y - y);
        panFrom = { x, y };
      } else if (kind === 'up' || kind === 'cancel') panFrom = null;
      return;
    }
    const hit = hitTest(lastFrame, x, y);
    pointerHex.set(hit?.hex ?? null);
    if (kind === 'down') wrap.setPointerCapture(e.pointerId);
    handler()?.(kind, hit, lastFrame, e);
  };
  // Scroll pans; pinch or Cmd+scroll zooms about the cursor
  const wheel = (e: WheelEvent) => {
    const lastFrame = frame();
    if (!lastFrame) return;
    e.preventDefault();
    if (e.ctrlKey || e.metaKey) {
      const box = wrap.getBoundingClientRect();
      camera.zoomAt(
        Math.exp(-e.deltaY * 0.01),
        viewOf(lastFrame),
        e.clientX - box.left,
        e.clientY - box.top,
      );
    } else {
      camera.pan(viewOf(lastFrame), e.deltaX, e.deltaY);
    }
  };
  wrap.addEventListener('wheel', wheel, { passive: false });
  const handlers: [string, (e: PointerEvent) => void][] = [
    ['pointerdown', pointer('down')],
    ['pointermove', pointer('move')],
    ['pointerup', pointer('up')],
    ['pointercancel', pointer('cancel')],
    ['lostpointercapture', pointer('cancel')],
  ];
  for (const [type, f] of handlers) wrap.addEventListener(type, f as EventListener);
  const leave = () => pointerHex.set(null);
  wrap.addEventListener('pointerleave', leave);

  return () => {
    for (const [type, f] of handlers) wrap.removeEventListener(type, f as EventListener);
    wrap.removeEventListener('pointerleave', leave);
    wrap.removeEventListener('wheel', wheel);
    window.removeEventListener('keydown', keydown);
    window.removeEventListener('keyup', keyup);
  };
}
