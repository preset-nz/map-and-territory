// Hatch (epic 35): pen marks over the hexes painted on the layer's source freeform layer. The
// kind, its values and the style each terrain hatches in are Rust's (`hatch.rs`); the frame
// projection carries the style table and `frame.ts` hands this adapter the source's cells with it.
// The kernel (wasm, `src/lib/hatch-kernel.ts`) runs in the render worker. The raster is built in
// `hatch-raster.ts` and kept here, per layer: the host's delta encoder and prefix planner work
// per layer and know no dirty boxes, and the hatch sits above its source, so every source edit
// redraws it. Only this cache can be incremental (a changed hex re-hatches a box, not the map).
import { FreeformAdapter, type FreeformCell } from '@/layers/adapters/freeform-hex';
import {
  buildRaster,
  cappedScale,
  type Raster,
  type RasterInput,
  type Rect,
  updateRaster,
} from '@/layers/hatch-raster';
import type { LayerAdapter, RenderEnv } from '@/layers/types';
import { fnv1a } from '@/lib/fnv';
import { getHatchKernel } from '@/lib/hatch-kernel';

/** Variation's default, as Rust's kind gives it (`kinds.rs`). */
const DEFAULT_VARIATION = 0.35;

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

interface Entry {
  state: HatchState;
  /** What the raster depends on besides the cells; a change rebuilds it. */
  params: string;
  cells: Record<string, FreeformCell>;
  raster: Raster;
  canvas: OffscreenCanvas;
}

/** One raster per hatch layer, least recently drawn out first. The adapter isn't told a layer was deleted. */
const CACHE_SIZE = 16;
const cache = new Map<string, Entry>();

/** Empties the cache (tests; a render that must start cold). */
export function resetHatchCache() {
  cache.clear();
}

/** How many layers' rasters are held (tests). */
export const hatchCacheSize = () => cache.size;

function put(canvas: OffscreenCanvas, raster: Raster, rect: Rect) {
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const img = ctx.createImageData(rect.w, rect.h);
  for (let y = 0; y < rect.h; y++) {
    const from = ((rect.y + y) * raster.w + rect.x) * 4;
    img.data.set(raster.rgba.subarray(from, from + rect.w * 4), y * rect.w * 4);
  }
  ctx.putImageData(img, rect.x, rect.y);
}

function newCanvas(raster: Raster): OffscreenCanvas {
  const canvas = new OffscreenCanvas(raster.w, raster.h);
  put(canvas, raster, { x: 0, y: 0, w: raster.w, h: raster.h });
  return canvas;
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
    i.density,
    i.variation,
    fnv1a([JSON.stringify(i.styles)]),
    fnv1a([JSON.stringify(i.fills)]),
  ].join('|') + (state.seed ?? '');

export const HatchAdapter: LayerAdapter<HatchState> = {
  title: 'Hatch',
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
    const d = size(entry.raster);
    ctx.drawImage(entry.canvas as CanvasImageSource, 0, 0, d.w, d.h);
  },
  getInvalidationKey(state) {
    // the source's cells as the freeform layer keys them (its opacity is not the hatch's), then
    // everything else the picture depends on; the host memoises a key per state object
    const cells = FreeformAdapter.getInvalidationKey({ cells: state.cells ?? {}, opacity: 1 });
    const styles = fnv1a([JSON.stringify(state.styles ?? {})]);
    const fills = fnv1a([JSON.stringify(state.fills ?? {})]);
    return `hatch:${state.inkShade ?? -0.2}|${state.density ?? 1}|${state.variation ?? DEFAULT_VARIATION}|${styles}|${fills}|${cells}`;
  },
  serialize(state) {
    return {
      inkShade: state.inkShade ?? -0.2,
      density: state.density ?? 1,
      variation: state.variation ?? DEFAULT_VARIATION,
    };
  },
  deserialize(raw) {
    const base = (raw ?? {}) as Partial<HatchState>;
    return {
      inkShade: base.inkShade ?? -0.2,
      density: base.density ?? 1,
      variation: base.variation ?? DEFAULT_VARIATION,
    };
  },
};

export const HatchType = {
  id: 'hatch',
  title: 'Hatch',
  defaultState: { inkShade: -0.2, density: 1, variation: DEFAULT_VARIATION },
  adapter: HatchAdapter,
  policy: { canDelete: true, canDuplicate: true },
} as const;
