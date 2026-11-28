// Hatch (epic 35): pen marks over the hexes painted on the layer's source freeform layer. The
// kind, its values and the style each terrain hatches in are Rust's (`hatch.rs`); the frame
// projection carries the style table and `frame.ts` hands this adapter the source's cells with it.
// The kernel (wasm, `src/lib/hatch-kernel.ts`) runs in the render worker. The raster is built in
// `hatch-raster.ts` and kept here, per layer: the host's delta encoder and prefix planner work
// per layer and know no dirty boxes, and the hatch sits above its source, so every source edit
// redraws it. Only this cache can be incremental (a changed hex re-hatches a box, not the map).
import { FreeformAdapter, type FreeformCell } from '@/layers/adapters/freeform-hex';
import {
  allocRaster,
  buildRaster,
  cappedScale,
  coversPaperRect,
  maxToneMargin,
  planSharp,
  type Raster,
  type RasterInput,
  type Rect,
  renderRect,
  updateRaster,
} from '@/layers/hatch-raster';
import type { LayerAdapter, RenderEnv } from '@/layers/types';
import { fnv1a } from '@/lib/fnv';
import { getHatchKernel, type HatchKernel } from '@/lib/hatch-kernel';

/** Variation's default, as Rust's kind gives it (`kinds.rs`). */
const DEFAULT_VARIATION = 0.5;

/** The patterns the kernel draws. */
export type HatchPattern = 'lines' | 'dashes' | 'stipple' | 'crosses';

/** How one terrain hatches, as Rust's `HatchStyle` mirrors it. Spacing is a fraction of the hex size. */
export interface HatchStyle {
  pattern: HatchPattern;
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

/** The style table in the projection: palette node id, then terrain id. */
export type HatchStyles = Record<string, Record<string, HatchStyle>>;

export interface HatchState {
  /** What colour the marks are: each hex's own (default) or the grid's ink. */
  ink?: 'hex' | 'grid';
  /** The grid's ink, from the frame; used when `ink` is 'grid'. */
  gridInk?: string;
  /** How far the ink moves from the hex colour; negative is darker. */
  inkShade?: number;
  /** How close the marks sit; 1 is the terrain's own spacing. */
  density?: number;
  /** How much each mark's shade differs, 0 to 1; 0 is every mark the same. */
  variation?: number;
  /** The source layer's painted hexes (`frame.ts` gathers them). Empty when it has none or is gone. */
  cells?: Record<string, FreeformCell>;
  /** The map's palette's styles: terrain id to style, from the projection. */
  styles?: Record<string, HatchStyle>;
  /** Terrain id to CSS fill, for the ink's colour. */
  fills?: Record<string, string>;
  /** The layer's id: the cache's key. */
  seed?: string;
}

/**
 * The part of the map hatched at screen resolution (story 5): the visible paper plus a margin,
 * at device pixels per paper px, drawn over the whole-map raster. It is filled in bands, top to
 * bottom, a few milliseconds a frame, so a settle never holds the worker for a whole view.
 */
interface Sharp {
  raster: Raster;
  canvas: OffscreenCanvas;
  /** The device px per paper px it was asked for (the raster's own is lower when capped). */
  want: number;
  /** Rows of the raster drawn so far, from the top. */
  done: number;
  /** The cells it was last brought up to. */
  cells: Record<string, FreeformCell>;
}

interface Entry {
  state: HatchState;
  /** What the raster depends on besides the cells; a change rebuilds it. */
  params: string;
  cells: Record<string, FreeformCell>;
  raster: Raster;
  canvas: OffscreenCanvas;
  sharp?: Sharp;
}

/** Time a frame may spend filling the sharp raster, and the pixels of one band. */
const BAND_BUDGET_MS = 25;
const BAND_PIXELS = 1 << 19;
/** Sharp rasters kept at once (each is up to 128 MB with its canvas), most recent first. */
const SHARP_KEPT = 2;
/** A sharp raster is only worth it where the whole-map one is this much too coarse. */
const SHARP_WORTH = 1.05;

/** One raster per hatch layer, least recently drawn out first. The adapter isn't told a layer was deleted. */
const CACHE_SIZE = 16;
const cache = new Map<string, Entry>();

/** Empties the cache (tests; a render that must start cold). */
export function resetHatchCache() {
  cache.clear();
}

/** How many layers' rasters are held (tests). */
export const hatchCacheSize = () => cache.size;

/** Copies `rect` (the paper's raster px) of the raster onto its canvas. */
function put(canvas: OffscreenCanvas, raster: Raster, rect: Rect) {
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const lx = rect.x - raster.x;
  const ly = rect.y - raster.y;
  const img = ctx.createImageData(rect.w, rect.h);
  for (let y = 0; y < rect.h; y++) {
    const from = ((ly + y) * raster.w + lx) * 4;
    img.data.set(raster.rgba.subarray(from, from + rect.w * 4), y * rect.w * 4);
  }
  ctx.putImageData(img, lx, ly);
}

function newCanvas(raster: Raster): OffscreenCanvas {
  const canvas = new OffscreenCanvas(raster.w, raster.h);
  put(canvas, raster, { x: raster.x, y: raster.y, w: raster.w, h: raster.h });
  return canvas;
}

/** Fills the next bands of the sharp raster until the frame's time is spent; true when it is whole. */
function stepSharp(kernel: HatchKernel, sharp: Sharp, input: RasterInput): boolean {
  const { raster } = sharp;
  // a band's crop carries the kernel's margin above and below, so a thin band re-hatches mostly margin
  const rows = Math.max(
    8,
    Math.floor(BAND_PIXELS / raster.w),
    2 * Math.ceil(maxToneMargin(kernel, input)),
  );
  const started = performance.now();
  while (sharp.done < raster.h) {
    const band = {
      x: raster.x,
      y: raster.y + sharp.done,
      w: raster.w,
      h: Math.min(rows, raster.h - sharp.done),
    };
    renderRect(kernel, raster, band, input);
    put(sharp.canvas, raster, band);
    sharp.done += band.h;
    if (performance.now() - started > BAND_BUDGET_MS) break;
  }
  return sharp.done >= raster.h;
}

function inputOf(state: HatchState, env: RenderEnv): RasterInput {
  return {
    cells: state.cells ?? {},
    styles: state.styles ?? {},
    fills: state.fills ?? {},
    // as the freeform layer lays the grid out
    hexSize: Math.max(4, env.grid?.size ?? 16),
    orientation: env.grid?.orientation === 'flat' ? 'flat' : 'pointy',
    paper: env.size,
    scale: cappedScale(env.size, env.deviceScale / env.zoom),
    inkShade: state.inkShade ?? -0.2,
    ink: state.ink === 'grid' ? (state.gridInk ?? '#000000') : undefined,
    density: state.density ?? 1,
    variation: state.variation ?? DEFAULT_VARIATION,
    // the shade's seed is the layer's id, so it holds across save and load
    shadeSeed: Number.parseInt(fnv1a([state.seed ?? '']), 16),
  };
}

const paramsKey = (state: HatchState, i: RasterInput) =>
  [
    i.paper.w,
    i.paper.h,
    i.hexSize,
    i.orientation,
    i.scale,
    i.inkShade,
    i.ink ?? '',
    i.density,
    i.variation,
    fnv1a([JSON.stringify(i.styles)]),
    fnv1a([JSON.stringify(i.fills)]),
  ].join('|') + (state.seed ?? '');

/**
 * Brings the sharp raster up to date and, once the view has settled, starts or continues it.
 * An edit re-hatches a box in the rows already drawn (the rest is drawn from the new cells when
 * its band comes), so both rasters stay right while zoomed and a stroke costs a box, not a
 * re-hatch of the view. The raster is kept through pans while it still holds the visible area at
 * the zoom it was made for, and let go when the zoom no longer needs it.
 */
function updateSharp(
  kernel: HatchKernel,
  entry: Entry,
  input: RasterInput,
  env: RenderEnv,
): Sharp | undefined {
  let sharp = entry.sharp;
  if (sharp && sharp.cells !== input.cells) {
    const r = sharp.raster;
    const dirty = updateRaster(
      kernel,
      r,
      sharp.cells,
      { ...input, scale: r.scale },
      {
        x: r.x,
        y: r.y,
        w: r.w,
        h: sharp.done,
      },
    );
    if (dirty) put(sharp.canvas, r, dirty);
    sharp.cells = input.cells;
  }
  const visible = env.visible;
  if (!env.settled || !visible || !(visible.w > 0 && visible.h > 0)) return sharp;

  const want = env.deviceScale;
  if (want <= entry.raster.scale * SHARP_WORTH) {
    entry.sharp = undefined;
    return undefined;
  }
  if (
    !sharp ||
    Math.abs(sharp.want - want) > want * 1e-6 ||
    !coversPaperRect(sharp.raster, visible)
  ) {
    const plan = planSharp(input.paper, visible, want);
    if (!plan) return sharp;
    const raster = allocRaster({ ...input, scale: plan.scale }, plan.rect);
    sharp = {
      raster,
      canvas: new OffscreenCanvas(raster.w, raster.h),
      want,
      done: 0,
      cells: input.cells,
    };
    entry.sharp = sharp;
  }
  if (sharp.done < sharp.raster.h) {
    const whole = stepSharp(kernel, sharp, { ...input, scale: sharp.raster.scale });
    if (!whole) env.requestRedraw?.();
  }
  return sharp;
}

/** Keeps the sharp rasters of the layers drawn most recently, and lets go of the rest. */
function trimSharps() {
  let kept = 0;
  for (const entry of [...cache.values()].reverse()) {
    if (!entry.sharp) continue;
    if (kept < SHARP_KEPT) kept++;
    else entry.sharp = undefined;
  }
}

/** How many layers hold a sharp raster (tests). */
export const hatchSharpCount = () => [...cache.values()].filter((e) => e.sharp).length;

export const HatchAdapter: LayerAdapter<HatchState> = {
  title: 'Hatch',
  settles: true,
  drawMain(ctx, state, env) {
    const kernel = getHatchKernel();
    if (!kernel) return;
    const input = inputOf(state, env);
    if (Object.keys(input.cells).length === 0) return;
    const size = (r: Raster) => ({ w: r.w / r.scale, h: r.h / r.scale });

    if (env.exporting) {
      // the export's raster is at print scale: not cached, so it never evicts the screen's
      const raster = buildRaster(kernel, input);
      const d = size(raster);
      ctx.drawImage(newCanvas(raster) as CanvasImageSource, 0, 0, d.w, d.h);
      return;
    }

    const seed = state.seed ?? '';
    const params = paramsKey(state, input);
    let entry = cache.get(seed);
    if (entry && entry.params === params) {
      if (entry.state !== state && entry.cells !== input.cells) {
        // same look, other cells: re-hatch a box round what changed
        const dirty = updateRaster(kernel, entry.raster, entry.cells, input);
        if (dirty) put(entry.canvas, entry.raster, dirty);
      }
      entry.state = state;
      entry.cells = input.cells;
    } else {
      const raster = buildRaster(kernel, input);
      entry = { state, params, cells: input.cells, raster, canvas: newCanvas(raster) };
    }
    cache.delete(seed);
    cache.set(seed, entry);
    if (cache.size > CACHE_SIZE) cache.delete(cache.keys().next().value as string);
    const sharp = updateSharp(kernel, entry, input, env);
    trimSharps();
    const d = size(entry.raster);
    if (!sharp || sharp.done === 0) {
      ctx.drawImage(entry.canvas as CanvasImageSource, 0, 0, d.w, d.h);
      return;
    }
    // the sharp rows replace the whole-map raster where they are, so no blurred ink shows round them
    const r = sharp.raster;
    const hole = { x: r.x / r.scale, y: r.y / r.scale, w: r.w / r.scale, h: sharp.done / r.scale };
    ctx.save();
    ctx.beginPath();
    ctx.rect(-1, -1, env.size.w + 2, env.size.h + 2);
    ctx.rect(hole.x, hole.y, hole.w, hole.h);
    ctx.clip('evenodd');
    ctx.drawImage(entry.canvas as CanvasImageSource, 0, 0, d.w, d.h);
    ctx.restore();
    ctx.drawImage(
      sharp.canvas as CanvasImageSource,
      0,
      0,
      r.w,
      sharp.done,
      hole.x,
      hole.y,
      hole.w,
      hole.h,
    );
  },
  getInvalidationKey(state) {
    // the source's cells as the freeform layer keys them (its opacity is not the hatch's), then
    // everything else the picture depends on; the host memoises a key per state object
    const cells = FreeformAdapter.getInvalidationKey({ cells: state.cells ?? {}, opacity: 1 });
    const styles = fnv1a([JSON.stringify(state.styles ?? {})]);
    const fills = fnv1a([JSON.stringify(state.fills ?? {})]);
    return `hatch:${state.ink ?? 'hex'}|${state.ink === 'grid' ? (state.gridInk ?? '') : ''}|${state.inkShade ?? -0.2}|${state.density ?? 1}|${state.variation ?? DEFAULT_VARIATION}|${styles}|${fills}|${cells}`;
  },
  serialize(state) {
    return {
      ink: state.ink ?? 'hex',
      inkShade: state.inkShade ?? -0.2,
      density: state.density ?? 1,
      variation: state.variation ?? DEFAULT_VARIATION,
    };
  },
  deserialize(raw) {
    const base = (raw ?? {}) as Partial<HatchState>;
    return {
      ink: base.ink === 'grid' ? 'grid' : 'hex',
      inkShade: base.inkShade ?? -0.2,
      density: base.density ?? 1,
      variation: base.variation ?? DEFAULT_VARIATION,
    };
  },
};

export const HatchType = {
  id: 'hatch',
  title: 'Hatch',
  defaultState: { ink: 'hex', inkShade: -0.2, density: 1, variation: DEFAULT_VARIATION },
  adapter: HatchAdapter,
  policy: { canDelete: true, canDuplicate: true },
} as const;
