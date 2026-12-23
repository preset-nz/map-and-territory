// A location's icon (epic 39): the mask Rust rasterised (black, the shape in its alpha, 512 px
// on the long side), filled with one colour and drawn at the place's size.
//
// The mask is far bigger than it is drawn, and one bilinear step from 512 px to 30 px skips most
// of its pixels, so thin lines break up. So it is halved step by step (each step averages four
// pixels) and drawn from the smallest step that is still no smaller than the target. The tinted
// steps are kept per bitmap and colour, so pan and zoom don't make them again.

/**
 * The name the worker holds the mask of an icon's closed insides under, beside the icon's own
 * path: no path holds a NUL.
 */
const INSIDES = '\u0000inside:';
export const insidesOf = (path: string) => INSIDES + path;
/** The icon's path when `name` is its insides', else null. */
export const insidesPath = (name: string) =>
  name.startsWith(INSIDES) ? name.slice(INSIDES.length) : null;

/** A tinted step: its content is `w` × `h` from the canvas's top-left (`w`, `h` may be fractions). */
interface Step {
  canvas: OffscreenCanvas;
  w: number;
  h: number;
}

/** How many colours one mask keeps tinted: maps in one campaign differ in grid ink. */
const KEEP_INKS = 4;

// let go with the bitmap
const tinted = new WeakMap<ImageBitmap, Map<string, Step[]>>();

function canvasOf(w: number, h: number) {
  const canvas = new OffscreenCanvas(Math.ceil(w), Math.ceil(h));
  const ctx = canvas.getContext('2d');
  if (!ctx) return null;
  ctx.imageSmoothingEnabled = true;
  return { canvas, ctx };
}

/** The mask in `ink`, at its own size: on a canvas of its own, never the map's. */
function tint(mask: ImageBitmap, ink: string): Step | null {
  const made = canvasOf(mask.width, mask.height);
  if (!made) return null;
  made.ctx.drawImage(mask, 0, 0);
  made.ctx.globalCompositeOperation = 'source-in';
  made.ctx.fillStyle = ink;
  made.ctx.fillRect(0, 0, mask.width, mask.height);
  return { canvas: made.canvas, w: mask.width, h: mask.height };
}

function halve(from: Step): Step | null {
  const w = from.w / 2;
  const h = from.h / 2;
  const made = canvasOf(w, h);
  if (!made) return null;
  made.ctx.drawImage(from.canvas, 0, 0, from.w, from.h, 0, 0, w, h);
  return { canvas: made.canvas, w, h };
}

/** The tinted step to draw when the long side lands on `target` device px. */
export function tintedMask(mask: ImageBitmap, ink: string, target: number): Step | null {
  let inks = tinted.get(mask);
  if (!inks) {
    inks = new Map();
    tinted.set(mask, inks);
  }
  let steps = inks.get(ink);
  if (!steps) {
    const full = tint(mask, ink);
    if (!full) return null;
    if (inks.size >= KEEP_INKS) inks.clear();
    steps = [full];
    inks.set(ink, steps);
  }
  let i = 0;
  for (;;) {
    const step = steps[i] as Step;
    if (Math.max(step.w, step.h) / 2 < Math.max(1, target)) return step;
    const next = steps[i + 1] ?? halve(step);
    if (!next) return step;
    steps[i + 1] = next;
    i++;
  }
}

/** The size the mask is drawn at, its long side `side`. */
export function iconSize(mask: { width: number; height: number }, side: number) {
  const long = Math.max(mask.width, mask.height, 1);
  return { w: (side * mask.width) / long, h: (side * mask.height) / long };
}

/** The mask in `ink`, `w` × `h` paper px centred on `(x, y)`; `scale` is device px per paper px. */
export function drawIcon(
  ctx: CanvasRenderingContext2D,
  mask: ImageBitmap,
  ink: string,
  x: number,
  y: number,
  { w, h }: { w: number; h: number },
  scale: number,
) {
  const step = tintedMask(mask, ink, Math.max(w, h) * scale);
  if (!step) return;
  ctx.save();
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(step.canvas, 0, 0, step.w, step.h, x - w / 2, y - h / 2, w, h);
  ctx.restore();
}
