// The hatch layer's raster (epic 35 story 3b), pure and canvas-free so jsdom can test it: the
// hexes painted on the source layer in, a premultiplication-free RGBA buffer out (ink colour,
// alpha = coverage). The adapter puts it on a canvas.
//
// How it is built. Each style (one terrain's look, from Rust's `hatch::styles`) gets a tone
// raster: the style's `tone` inside its hexes, 0 outside, tested at pixel centres. The kernel
// hatches it with a frame that places the crop in the global raster, so marks stay put whatever
// the crop; cell patterns (stipple, crosses) then draw whole marks that overhang a hex edge.
// Colour is a parallel buffer: each pixel takes the ink of the nearest painted hex centre within
// the mark reach, so an overhanging mark gets its own hex's colour, the same whichever order
// the cells came in. A single function (`renderRect`) draws a rectangle of it from scratch; a
// full build is a rectangle of the whole raster and a dirty update one around the changed hexes.

import { parseAxialKey } from '@/layers/hex-utils';
import type { HatchKernel, KernelParams } from '@/lib/hatch-kernel';
import { toPoint } from '@/lib/hex/layout';
import { inkShift, lightness, type Rgb, shiftLightness } from '@/lib/oklab';

/** How one terrain hatches, as Rust's `HatchStyle` carries it. Spacing is a fraction of the hex size. */
export interface RasterStyle {
  pattern: 'lines' | 'dashes' | 'stipple' | 'crosses';
  layers: number;
  angle: number;
  spacing: number;
  weight: number;
  pen: number;
  crossSize: number;
  crossAspect: number;
  jitter: number;
  seed: number;
  tone: number;
}

export interface RasterCell {
  terrainId?: string;
  color?: string;
  /** This hex's own tone, 0..1, in place of its style's (shading from a noise layer). */
  tone?: number;
}

export interface RasterInput {
  cells: Record<string, RasterCell>;
  /** Terrain id to style (the table of the map's palette). A cell whose terrain has none is skipped. */
  styles: Record<string, RasterStyle>;
  /** Terrain id to CSS fill; a cell's own `color` wins. */
  fills: Record<string, string>;
  /** Centre-to-corner radius, paper px. */
  hexSize: number;
  orientation: 'pointy' | 'flat';
  /** The paper in paper px. The hex grid is centred on it, as the freeform layer draws it. */
  paper: { w: number; h: number };
  /** Raster px per paper px. */
  scale: number;
  /** How far the ink moves from the hex colour in OKLab lightness; negative is darker. */
  inkShade: number;
  /** One CSS colour for every mark; unset: each hex's own colour moved by `inkShade`. */
  ink?: string;
  /** Divides the spacing; tone is untouched. */
  density: number;
  /** 0..1: how far each mark's shade strays from the ink (0 or absent: every mark the same). */
  variation?: number;
  /** Seeds the per-mark shade (from the layer's id); the kernel's geometry seed is the style's own. */
  shadeSeed?: number;
}

/** The most a mark's lightness strays at Variation 1, in OKLab L (0.3 of the range: at the default 0.5, a mark is up to 0.15 lighter or darker than the ink). */
export const MAX_MARK_SHADE = 0.3;

/** A mark's shade offset in [-1, 1]: a hash of its id and the layer's seed, and nothing else. */
export function markOffset(mark: number, seed: number): number {
  let h = (mark ^ Math.imul(seed | 0, 0x9e3779b1)) >>> 0;
  h ^= h >>> 16;
  h = Math.imul(h, 0x85ebca6b);
  h ^= h >>> 13;
  h = Math.imul(h, 0xc2b2ae35);
  h ^= h >>> 16;
  return ((h >>> 0) / 0xffffffff) * 2 - 1;
}

export interface Raster {
  /** Where its top-left pixel sits in the paper's raster at this scale (0, 0 for the whole map). */
  x: number;
  y: number;
  w: number;
  h: number;
  scale: number;
  /** Non-premultiplied RGBA, row-major. */
  rgba: Uint8ClampedArray;
}

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** The most pixels a raster may have: 4096 x 4096. */
export const MAX_PIXELS = 4096 * 4096;

/** `scale`, lowered when the paper at that scale would pass `MAX_PIXELS`. */
export function cappedScale(paper: { w: number; h: number }, scale: number): number {
  const px = paper.w * scale * (paper.h * scale);
  return px <= MAX_PIXELS ? scale : scale * Math.sqrt(MAX_PIXELS / px);
}

const SQRT3 = Math.sqrt(3);

/** Whether the point is inside the hex centred on (cx, cy) of corner radius `size`. */
export function hexContains(
  orientation: 'pointy' | 'flat',
  size: number,
  dx: number,
  dy: number,
): boolean {
  // pointy: corners at (0, +-s) and (+-(sqrt3/2)s, +-s/2); flat is the same turned on its side
  const [u, v] =
    orientation === 'pointy' ? [Math.abs(dx), Math.abs(dy)] : [Math.abs(dy), Math.abs(dx)];
  return u <= (SQRT3 / 2) * size && v <= size - u / SQRT3;
}

/** One painted hex: where it is in raster px, its style and its ink. */
interface Hex {
  key: string;
  cx: number;
  cy: number;
  style: string;
  /** The colour before the ink shade. */
  css: string;
  ink: Rgb;
  /** Overrides the style's tone. */
  tone?: number;
}

const intersect = (a: Rect, b: Rect): Rect | null => {
  const x = Math.max(a.x, b.x);
  const y = Math.max(a.y, b.y);
  const x1 = Math.min(a.x + a.w, b.x + b.w);
  const y1 = Math.min(a.y + a.h, b.y + b.h);
  return x1 > x && y1 > y ? { x, y, w: x1 - x, h: y1 - y } : null;
};

const grow = (r: Rect, by: number): Rect => ({
  x: r.x - by,
  y: r.y - by,
  w: r.w + 2 * by,
  h: r.h + 2 * by,
});

const hexRect = (h: Hex, radius: number): Rect => {
  const x = Math.floor(h.cx - radius);
  const y = Math.floor(h.cy - radius);
  return { x, y, w: Math.ceil(h.cx + radius) - x + 1, h: Math.ceil(h.cy + radius) - y + 1 };
};

/** The kernel's params for a style: spacing in paper px, Density dividing it. */
function kernelParams(s: RasterStyle, input: RasterInput): KernelParams {
  return {
    pattern: s.pattern,
    layers: s.layers,
    spacing: Math.max(0.01, (s.spacing * input.hexSize) / Math.max(0.05, input.density)),
    angle: s.angle,
    weight: s.weight,
    pen: s.pen,
    crossSize: s.crossSize,
    crossAspect: s.crossAspect,
    jitter: s.jitter,
    seed: s.seed,
  };
}

function collectHexes(input: RasterInput): Hex[] {
  const origin = { x: input.paper.w / 2, y: input.paper.h / 2 };
  const layout = { size: input.hexSize, orientation: input.orientation, origin } as const;
  const inks = new Map<string, Rgb>();
  const out: Hex[] = [];
  for (const [key, cell] of Object.entries(input.cells)) {
    const id = cell.terrainId;
    if (id === undefined || !input.styles[id]) continue;
    const css = input.ink ?? cell.color ?? input.fills[id] ?? '#808080';
    let ink = inks.get(css);
    if (!ink) {
      ink = shiftLightness(css, input.ink ? 0 : inkShift(css, input.inkShade));
      inks.set(css, ink);
    }
    const c = toPoint(parseAxialKey(key), layout);
    out.push({
      key,
      cx: c.x * input.scale,
      cy: c.y * input.scale,
      style: id,
      css,
      ink,
      tone: cell.tone,
    });
  }
  return out;
}

/** The terrain ids and colours of two cell sets differ at these keys. */
function changedKeys(prev: Record<string, RasterCell>, next: Record<string, RasterCell>): string[] {
  const out: string[] = [];
  for (const k of Object.keys(next)) {
    const a = prev[k];
    const b = next[k];
    if (!a || a.terrainId !== b.terrainId || a.color !== b.color || a.tone !== b.tone) out.push(k);
  }
  for (const k of Object.keys(prev)) if (!(k in next)) out.push(k);
  return out;
}

/**
 * Draws `rect` of `raster` again from the cells, replacing what was there. Pixels outside the
 * rect are not touched and not read.
 */
export function renderRect(kernel: HatchKernel, raster: Raster, rect: Rect, input: RasterInput) {
  // `rect` and the raster's own extent are in the paper's raster px at this scale. A raster that
  // is part of the paper (the sharp one) still crops against the whole paper, so every pixel
  // is what the same pixel of the whole-map raster at this scale would be.
  const extent: Rect = { x: raster.x, y: raster.y, w: raster.w, h: raster.h };
  const whole = paperPx(input);
  const area = intersect(rect, extent);
  if (!area) return;
  const { scale } = input;
  const hexes = collectHexes(input);
  const radius = input.hexSize * scale;
  const byStyle = new Map<string, Hex[]>();
  for (const h of hexes) {
    const list = byStyle.get(h.style);
    if (list) list.push(h);
    else byStyle.set(h.style, [h]);
  }

  const variation = Math.min(1, Math.max(0, input.variation ?? 0));
  const marked = variation > 0;
  const cov = new Float32Array(area.w * area.h);
  const markOf = new Uint32Array(marked ? area.w * area.h : 0);
  const reach = new Map<string, number>();
  // style order is fixed, so a pixel two styles ink equally takes the same mark whatever order
  // the cells came in (a dirty update and a rebuild list them differently)
  for (const [id, list] of [...byStyle].sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0))) {
    const style = input.styles[id];
    const params = kernelParams(style, input);
    const margin = kernel.toneMargin(params, scale);
    reach.set(id, Math.max(margin, 1));
    let box: Rect | null = null;
    for (const h of list) {
      const r = hexRect(h, radius);
      box = box ? union(box, r) : r;
    }
    if (!box) continue;
    const crop = intersect(intersect(grow(box, margin), grow(area, margin)) ?? whole, whole);
    if (!crop || !intersect(grow(box, margin), grow(area, margin))) continue;
    const tone = new Float32Array(crop.w * crop.h);
    for (const h of list) {
      const r = intersect(hexRect(h, radius), crop);
      if (!r) continue;
      for (let y = r.y; y < r.y + r.h; y++) {
        const row = (y - crop.y) * crop.w - crop.x;
        for (let x = r.x; x < r.x + r.w; x++) {
          if (hexContains(input.orientation, radius, x + 0.5 - h.cx, y + 0.5 - h.cy)) {
            tone[row + x] = h.tone ?? style.tone;
          }
        }
      }
    }
    const frame = { origin: [crop.x / scale, crop.y / scale] as [number, number], scale };
    const { coverage: result, marks } = kernel.runMarked(
      tone,
      crop.w,
      crop.h,
      params,
      frame,
      marked,
    );
    const r = intersect(crop, area);
    if (!r) continue;
    for (let y = r.y; y < r.y + r.h; y++) {
      for (let x = r.x; x < r.x + r.w; x++) {
        const c = result[(y - crop.y) * crop.w + (x - crop.x)];
        const i = (y - area.y) * area.w + (x - area.x);
        if (c > cov[i]) {
          cov[i] = c;
          if (marks) markOf[i] = marks[(y - crop.y) * crop.w + (x - crop.x)];
        }
      }
    }
  }

  // ink: the nearest painted hex centre within the style's reach, in key order for ties
  const dist = new Float32Array(area.w * area.h).fill(Number.POSITIVE_INFINITY);
  const win = new Int32Array(area.w * area.h).fill(-1);
  const shades = new Map<string, Map<number, Rgb>>();
  const inkAt = (h: Hex, mark: number): Rgb => {
    if (!marked || mark === 0) return h.ink;
    let byMark = shades.get(h.css);
    if (!byMark) {
      byMark = new Map();
      shades.set(h.css, byMark);
    }
    let rgb = byMark.get(mark);
    if (!rgb) {
      const dL = markOffset(mark, input.shadeSeed ?? 0) * variation * MAX_MARK_SHADE;
      let shift = inkShift(h.css, input.inkShade);
      if (input.ink) {
        // one ink for every hex: a mark that would pass black or white goes the other way
        const L = lightness(h.css);
        shift = L + dL < 0 || L + dL > 1 ? -dL : dL;
        rgb = shiftLightness(h.css, shift);
      } else rgb = shiftLightness(h.css, shift + dL);
      byMark.set(mark, rgb);
    }
    return rgb;
  };
  const near = hexes
    .map((h) => ({ h, r: reach.get(h.style) ?? 1 }))
    .filter(({ h, r }) => intersect(hexRect(h, radius + r), area))
    .sort((a, b) => (a.h.key < b.h.key ? -1 : a.h.key > b.h.key ? 1 : 0));
  for (const [n, { h, r }] of near.entries()) {
    const box = intersect(hexRect(h, radius + r), area);
    if (!box) continue;
    for (let y = box.y; y < box.y + box.h; y++) {
      for (let x = box.x; x < box.x + box.w; x++) {
        const dx = x + 0.5 - h.cx;
        const dy = y + 0.5 - h.cy;
        if (!hexContains(input.orientation, radius + r, dx, dy)) continue;
        const i = (y - area.y) * area.w + (x - area.x);
        const d = dx * dx + dy * dy;
        if (d < dist[i]) {
          dist[i] = d;
          win[i] = n;
        }
      }
    }
  }

  for (let y = 0; y < area.h; y++) {
    for (let x = 0; x < area.w; x++) {
      const i = y * area.w + x;
      const o = ((area.y + y - raster.y) * raster.w + area.x + x - raster.x) * 4;
      const c = cov[i];
      if (c > 0 && win[i] >= 0) {
        const rgb = inkAt(near[win[i]].h, marked ? markOf[i] : 0);
        raster.rgba[o] = rgb[0];
        raster.rgba[o + 1] = rgb[1];
        raster.rgba[o + 2] = rgb[2];
        raster.rgba[o + 3] = Math.round(Math.min(1, c) * 255);
      } else {
        raster.rgba[o] = raster.rgba[o + 1] = raster.rgba[o + 2] = raster.rgba[o + 3] = 0;
      }
    }
  }
}

function union(a: Rect, b: Rect): Rect {
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  return {
    x,
    y,
    w: Math.max(a.x + a.w, b.x + b.w) - x,
    h: Math.max(a.y + a.h, b.y + b.h) - y,
  };
}

/** The raster for `input`, all of it. */
export function buildRaster(kernel: HatchKernel, input: RasterInput): Raster {
  const w = Math.max(1, Math.ceil(input.paper.w * input.scale));
  const h = Math.max(1, Math.ceil(input.paper.h * input.scale));
  const raster = allocRaster(input, { x: 0, y: 0, w, h });
  renderRect(kernel, raster, { x: 0, y: 0, w, h }, input);
  return raster;
}

/**
 * The most tone margin any style of `input` needs, in raster px: a band of rows cheaper than
 * about twice this spends more on the margin it re-hatches than on the rows it wants.
 */
export function maxToneMargin(kernel: HatchKernel, input: RasterInput): number {
  let m = 0;
  for (const style of Object.values(input.styles)) {
    m = Math.max(m, kernel.toneMargin(kernelParams(style, input), input.scale));
  }
  return m;
}

/** The whole paper in raster px at `input.scale`. */
export function paperPx(input: RasterInput): Rect {
  return {
    x: 0,
    y: 0,
    w: Math.max(1, Math.ceil(input.paper.w * input.scale)),
    h: Math.max(1, Math.ceil(input.paper.h * input.scale)),
  };
}

/** An empty raster for `rect` of the paper's raster at `input.scale`. Nothing is drawn yet. */
export function allocRaster(input: RasterInput, rect: Rect): Raster {
  return {
    x: rect.x,
    y: rect.y,
    w: rect.w,
    h: rect.h,
    scale: input.scale,
    rgba: new Uint8ClampedArray(rect.w * rect.h * 4),
  };
}

/** The sharp raster for a view: its scale and the part of the paper's raster it holds. */
export interface SharpPlan {
  scale: number;
  rect: Rect;
}

/** How far past the visible area the sharp raster reaches, as a fraction of it on each side. */
const SHARP_MARGINS = [0.5, 0.25, 0.1, 0];

/**
 * What to hatch at screen resolution: `visible` (paper px) plus a margin, at `scale` (device px
 * per paper px). The margin is as wide as the pixel budget allows (half a screen each side,
 * down to none); only if the visible area alone passes the budget does the scale fall. The rect
 * is whole pixels of the paper's raster at the returned scale, and never leaves the paper.
 */
export function planSharp(
  paper: { w: number; h: number },
  visible: Rect,
  scale: number,
): SharpPlan | null {
  if (!(visible.w > 0 && visible.h > 0 && scale > 0)) return null;
  const grown = (m: number): Rect => {
    const x = Math.max(0, visible.x - visible.w * m);
    const y = Math.max(0, visible.y - visible.h * m);
    return {
      x,
      y,
      w: Math.min(paper.w, visible.x + visible.w * (1 + m)) - x,
      h: Math.min(paper.h, visible.y + visible.h * (1 + m)) - y,
    };
  };
  let r = grown(0);
  for (const m of SHARP_MARGINS) {
    r = grown(m);
    if (r.w * scale * (r.h * scale) <= MAX_PIXELS) break;
  }
  const s = cappedScale(r, scale);
  const x0 = Math.max(0, Math.floor(r.x * s));
  const y0 = Math.max(0, Math.floor(r.y * s));
  const x1 = Math.min(Math.ceil(paper.w * s), Math.ceil((r.x + r.w) * s));
  const y1 = Math.min(Math.ceil(paper.h * s), Math.ceil((r.y + r.h) * s));
  return { scale: s, rect: { x: x0, y: y0, w: Math.max(1, x1 - x0), h: Math.max(1, y1 - y0) } };
}

/** Whether `raster` holds all of `visible` (paper px). */
export function coversPaperRect(raster: Raster, visible: Rect): boolean {
  const s = raster.scale;
  const e = 1e-6;
  return (
    raster.x <= visible.x * s + e &&
    raster.y <= visible.y * s + e &&
    raster.x + raster.w >= (visible.x + visible.w) * s - e &&
    raster.y + raster.h >= (visible.y + visible.h) * s - e
  );
}

/**
 * Brings `raster` (built for `prevCells` and otherwise the same input) up to `input.cells`,
 * redrawing only a box round the hexes that changed: their own box plus `3 * maxSpacingPx +
 * toneMargin`, which covers what a changed tone moves (the kernel reads tone up to `toneMargin`
 * away) and the colour reach. Every style that touches the box is hatched again there, and the
 * box is replaced, not blended. Returns the box, or null when no hex changed. `within` limits the
 * box (a raster only part drawn).
 */
export function updateRaster(
  kernel: HatchKernel,
  raster: Raster,
  prevCells: Record<string, RasterCell>,
  input: RasterInput,
  within?: Rect,
): Rect | null {
  const changed = changedKeys(prevCells, input.cells);
  if (changed.length === 0) return null;
  const origin = { x: input.paper.w / 2, y: input.paper.h / 2 };
  const layout = { size: input.hexSize, orientation: input.orientation, origin } as const;
  const radius = input.hexSize * input.scale + 1;
  let box: Rect | null = null;
  for (const k of changed) {
    const c = toPoint(parseAxialKey(k), layout);
    const r = hexRect(
      { key: k, cx: c.x * input.scale, cy: c.y * input.scale, style: '', css: '', ink: [0, 0, 0] },
      radius,
    );
    box = box ? union(box, r) : r;
  }
  if (!box) return null;
  let margin = 0;
  for (const style of Object.values(input.styles)) {
    const p = kernelParams(style, input);
    margin = Math.max(margin, 3 * p.spacing * input.scale + kernel.toneMargin(p, input.scale));
  }
  const dirty = intersect(
    grow(box, Math.ceil(margin)),
    within ?? { x: raster.x, y: raster.y, w: raster.w, h: raster.h },
  );
  if (!dirty) return null;
  renderRect(kernel, raster, dirty, input);
  return dirty;
}
