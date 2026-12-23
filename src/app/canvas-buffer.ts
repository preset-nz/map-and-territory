// The canvas element keeps one CSS size, at least as big as the view (the screen's), with the
// bitmap at one device pixel each. Its box then never follows the window, so the browser has
// nothing to stretch while the worker's picture at the new size is on its way (triage row 4).
// The canvas sits at the wrapper's top left and the wrapper clips it.
import { bitmapSize } from '@/render/geometry';

type Size = { w: number; h: number };

/** `current`, unless the view no longer fits in it: then one that holds both and the screen. */
export function bufferFor(current: Size | null, view: Size, screen: Size): Size {
  if (current && view.w <= current.w && view.h <= current.h) return current;
  return {
    w: Math.max(view.w, screen.w, current?.w ?? 0),
    h: Math.max(view.h, screen.h, current?.h ?? 0),
  };
}

export function sizeCanvas(canvas: HTMLCanvasElement, buffer: Size, pixelRatio: number) {
  const device = bitmapSize(buffer, pixelRatio);
  canvas.style.width = `${device.w / (pixelRatio || 1)}px`;
  canvas.style.height = `${device.h / (pixelRatio || 1)}px`;
}
