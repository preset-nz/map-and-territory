// Epic 35 story 3b: the adapter's cache. The raster itself is tested canvas-free; here the canvas
// is a recording stand-in (jsdom has no OffscreenCanvas).
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  HatchAdapter,
  type HatchState,
  type HatchStyle,
  hatchCacheSize,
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
    ctx: { drawImage: (...a: unknown[]) => calls.push(a) } as unknown as CanvasRenderingContext2D,
    calls,
  };
}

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
});
