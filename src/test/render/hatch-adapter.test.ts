// Epic 35 story 3b: the adapter's cache. The raster itself is tested canvas-free; here the canvas
// is a recording stand-in (jsdom has no OffscreenCanvas).
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  HatchAdapter,
  type HatchState,
  type HatchStyle,
  hatchCacheSize,
  hatchSharpCount,
  resetHatchCache,
} from '@/layers/adapters/hatch';
import type { RenderEnv } from '@/layers/types';
import { setHatchKernel } from '@/lib/hatch-kernel';
import { testKernel } from './hatch-wasm';

const made: FakeCanvas[] = [];
class FakeCanvas {
  puts: unknown[][] = [];
  constructor(
    public width: number,
    public height: number,
  ) {
    made.push(this);
  }
  getContext() {
    return {
      createImageData: (w: number, h: number) => ({ data: new Uint8ClampedArray(w * h * 4) }),
      putImageData: (...a: unknown[]) => {
        this.puts.push(a);
      },
    };
  }
}

const style: HatchStyle = {
  pattern: 'lines',
  layers: 1,
  angle: 30,
  spacing: 0.2,
  weight: 1,
  pen: 1,
  crossSize: 1,
  crossAspect: 1,
  jitter: 0,
  seed: 3,
  tone: 0.5,
};

const state = (cells: HatchState['cells'], over: Partial<HatchState> = {}): HatchState => ({
  inkShade: -0.2,
  density: 1,
  cells,
  styles: { water: style },
  fills: { water: '#4466aa' },
  seed: 'layer-1',
  ...over,
});

const env = (over: Partial<RenderEnv> = {}): RenderEnv => ({
  zoom: 1,
  pixelRatio: 2,
  deviceScale: 2,
  size: { w: 200, h: 120 },
  paperRect: { x: 0, y: 0, w: 200, h: 120 },
  camera: { x: 0, y: 0, zoom: 1 },
  grid: { size: 20, orientation: 'pointy' },
  ...over,
});

function ctx() {
  const calls: unknown[][] = [];
  return {
    ctx: {
      drawImage: (...a: unknown[]) => calls.push(a),
      save: () => {},
      restore: () => {},
      beginPath: () => {},
      rect: () => {},
      clip: () => {},
    } as unknown as CanvasRenderingContext2D,
    calls,
  };
}

/** A view zoomed in on part of the paper, as the host's env describes it. */
const zoomed = (over: Partial<RenderEnv> = {}): RenderEnv =>
  env({
    zoom: 8,
    deviceScale: 16,
    camera: { x: 60, y: 30, zoom: 8 },
    visible: { x: 60, y: 30, w: 25, h: 15 },
    ...over,
  });

beforeAll(async () => {
  vi.stubGlobal('OffscreenCanvas', FakeCanvas);
  await testKernel();
});
beforeEach(async () => {
  made.length = 0;
  resetHatchCache();
  setHatchKernel(await testKernel());
});
afterEach(() => setHatchKernel(null));

const water = { '0,0': { terrainId: 'water' }, '1,0': { terrainId: 'water' } };

describe('the hatch adapter', () => {
  it('draws nothing without the kernel, or without cells', () => {
    const a = ctx();
    setHatchKernel(null);
    HatchAdapter.drawMain?.(a.ctx, state(water), env());
    expect(a.calls).toEqual([]);
    setHatchKernel(null);
    const b = ctx();
    HatchAdapter.drawMain?.(b.ctx, state({}), env());
    expect(b.calls).toEqual([]);
  });

  it('draws the raster at paper size and keeps it for the same state', async () => {
    setHatchKernel(await testKernel());
    const a = ctx();
    const s = state(water);
    HatchAdapter.drawMain?.(a.ctx, s, env());
    expect(a.calls).toHaveLength(1);
    const [, x, y, w, h] = a.calls[0] as [unknown, number, number, number, number];
    expect([x, y]).toEqual([0, 0]);
    expect(w).toBeGreaterThanOrEqual(200);
    expect(h).toBeGreaterThanOrEqual(120);
    expect(made).toHaveLength(1);
    HatchAdapter.drawMain?.(a.ctx, s, env({ zoom: 3, deviceScale: 6 }));
    // zoom moves the camera, not the raster: still one canvas
    expect(made).toHaveLength(1);
    expect(a.calls).toHaveLength(2);
    HatchAdapter.drawMain?.(a.ctx, state(water), env());
    expect(made).toHaveLength(1);
  });

  it('updates its canvas in a box when only the cells change', () => {
    const a = ctx();
    HatchAdapter.drawMain?.(a.ctx, state(water), env());
    const first = made[0];
    const putsBefore = first.puts.length;
    HatchAdapter.drawMain?.(a.ctx, state({ ...water, '0,1': { terrainId: 'water' } }), env());
    expect(made).toHaveLength(1);
    expect(first.puts.length).toBe(putsBefore + 1);
    const [img, x, y] = first.puts[putsBefore] as [{ data: Uint8ClampedArray }, number, number];
    expect(img.data.length).toBeLessThan(first.width * first.height * 4);
    expect(x + y).toBeGreaterThanOrEqual(0);
  });

  it('rebuilds when the look changes', () => {
    const a = ctx();
    HatchAdapter.drawMain?.(a.ctx, state(water), env());
    HatchAdapter.drawMain?.(a.ctx, state(water, { density: 2 }), env());
    expect(made).toHaveLength(2);
  });

  it('keeps one raster per layer and lets go of the oldest past sixteen', () => {
    const a = ctx();
    for (let i = 0; i < 20; i++) {
      HatchAdapter.drawMain?.(a.ctx, state(water, { seed: `l${i}` }), env());
    }
    expect(hatchCacheSize()).toBe(16);
  });

  it("draws an export from a raster of its own, and the screen's is not evicted", () => {
    const a = ctx();
    HatchAdapter.drawMain?.(a.ctx, state(water), env());
    expect(made).toHaveLength(1);
    const s = state(water);
    HatchAdapter.drawMain?.(a.ctx, s, env({ exporting: true, deviceScale: 4 }));
    HatchAdapter.drawMain?.(a.ctx, s, env({ exporting: true, deviceScale: 4 }));
    // two exports, two canvases, none cached
    expect(made).toHaveLength(3);
    expect(hatchCacheSize()).toBe(1);
    HatchAdapter.drawMain?.(a.ctx, state(water), env());
    expect(made).toHaveLength(3);
  });

  it('keys on the cells, the look and the styles, not on object identity', () => {
    const k = (s: HatchState) => HatchAdapter.getInvalidationKey(s);
    expect(k(state(water))).toBe(k(state({ ...water })));
    expect(k(state(water))).not.toBe(k(state({ '0,0': { terrainId: 'water' } })));
    expect(k(state(water))).not.toBe(k(state(water, { inkShade: 0 })));
    expect(k(state(water))).not.toBe(
      k(state(water, { styles: { water: { ...style, angle: 5 } } })),
    );
    expect(k(state(water))).not.toBe(k(state(water, { fills: { water: '#000000' } })));
  });

  describe('sharp at every zoom (story 5)', () => {
    it('draws only the whole-map raster until the view has settled', () => {
      const a = ctx();
      const s = state(water);
      HatchAdapter.drawMain?.(a.ctx, s, zoomed());
      expect(made).toHaveLength(1);
      expect(hatchSharpCount()).toBe(0);
      HatchAdapter.drawMain?.(a.ctx, s, zoomed({ settled: true }));
      expect(hatchSharpCount()).toBe(1);
      expect(made).toHaveLength(2);
      // the second canvas is the sharp one: device resolution over the visible area and a margin
      expect(made[1].width).toBeGreaterThan(25 * 16);
      expect(made[1].width).toBeLessThan(200 * 16);
    });

    it('does not make one where the whole-map raster is already sharp enough', () => {
      const a = ctx();
      HatchAdapter.drawMain?.(
        a.ctx,
        state(water),
        env({ settled: true, visible: { x: 0, y: 0, w: 200, h: 120 } }),
      );
      expect(hatchSharpCount()).toBe(0);
      expect(made).toHaveLength(1);
    });

    it('draws the sharp rows over the base, clipped round them, and keeps it through a pan inside the margin', () => {
      const a = ctx();
      const s = state(water);
      HatchAdapter.drawMain?.(a.ctx, s, zoomed({ settled: true }));
      const calls = a.calls.length;
      const canvases = made.length;
      // pan a little: the visible area moves, still inside what was hatched; unsettled
      const panned = zoomed({
        camera: { x: 64, y: 32, zoom: 8 },
        visible: { x: 64, y: 32, w: 25, h: 15 },
      });
      HatchAdapter.drawMain?.(a.ctx, s, panned);
      expect(made).toHaveLength(canvases);
      expect(a.calls.length).toBe(calls + 2); // base and sharp
      // settled again there: reused, not hatched again
      HatchAdapter.drawMain?.(a.ctx, s, { ...panned, settled: true });
      expect(made).toHaveLength(canvases);
      // out past the margin and settled: a new sharp raster
      const far = zoomed({
        camera: { x: 150, y: 80, zoom: 8 },
        visible: { x: 150, y: 80, w: 25, h: 15 },
        settled: true,
      });
      HatchAdapter.drawMain?.(a.ctx, s, far);
      expect(made).toHaveLength(canvases + 1);
    });

    it('hatches a new zoom, and lets go of the sharp raster when the zoom no longer needs it', () => {
      const a = ctx();
      const s = state(water);
      HatchAdapter.drawMain?.(a.ctx, s, zoomed({ settled: true }));
      HatchAdapter.drawMain?.(a.ctx, s, zoomed({ settled: true, deviceScale: 12, zoom: 6 }));
      expect(made).toHaveLength(3);
      HatchAdapter.drawMain?.(
        a.ctx,
        s,
        env({ settled: true, visible: { x: 0, y: 0, w: 200, h: 120 } }),
      );
      expect(hatchSharpCount()).toBe(0);
    });

    it('keeps the sharp raster right through an edit while zoomed', () => {
      const a = ctx();
      HatchAdapter.drawMain?.(a.ctx, state(water), zoomed({ settled: true }));
      const sharp = made[1];
      const puts = sharp.puts.length;
      // a hex near the visible area, in the rows drawn
      HatchAdapter.drawMain?.(a.ctx, state({ ...water, '3,2': { terrainId: 'water' } }), zoomed());
      expect(made).toHaveLength(2);
      expect(hatchSharpCount()).toBe(1);
      expect(sharp.puts.length).toBeGreaterThanOrEqual(puts);
    });

    it('spreads a big view over frames and asks for them', () => {
      const a = ctx();
      let asked = 0;
      const e = zoomed({
        settled: true,
        visible: { x: 0, y: 0, w: 200, h: 120 },
        deviceScale: 20,
        requestRedraw: () => asked++,
      });
      const s = state(water);
      const t = vi.spyOn(performance, 'now');
      // every reading is 100 ms later: one band per frame
      let clock = 0;
      t.mockImplementation(() => (clock += 100));
      HatchAdapter.drawMain?.(a.ctx, s, e);
      expect(asked).toBe(1);
      for (let i = 0; i < 400 && asked === i + 1; i++) HatchAdapter.drawMain?.(a.ctx, s, e);
      t.mockRestore();
      // with a real clock it finishes in a few frames, and stops asking
      for (let i = 0; i < 200; i++) HatchAdapter.drawMain?.(a.ctx, s, e);
      const before = asked;
      HatchAdapter.drawMain?.(a.ctx, s, e);
      expect(asked).toBe(before);
    });

    it('keeps sharp rasters for only the two layers drawn last', () => {
      const a = ctx();
      for (const seed of ['a', 'b', 'c']) {
        HatchAdapter.drawMain?.(a.ctx, state(water, { seed }), zoomed({ settled: true }));
      }
      expect(hatchSharpCount()).toBe(2);
    });

    it('draws an export with no sharp raster', () => {
      const a = ctx();
      HatchAdapter.drawMain?.(a.ctx, state(water), zoomed({ settled: true, exporting: true }));
      expect(hatchSharpCount()).toBe(0);
    });
  });
});
