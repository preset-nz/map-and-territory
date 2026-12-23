// Ink on dark's caches and what they are keyed on. No canvas runs here, so these assert the
// decisions (what is repainted, what the prefix cache may reuse), not pixels.
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { registerBuiltinLayers } from '@/layers/builtin';
import type { RenderEnv } from '@/layers/types';
import { DefaultPalette } from '@/palettes/defaults';
import { Canvas2DBackend } from '@/render/backends/canvas2d';
import { GroundCache, groundEnv, groundKey } from '@/render/ground';
import { PrefixPlanner } from '@/render/prefixCache';
import type { SceneFrame } from '@/render/types';

const marks = { ink: '#e6c35c', marked: ['sea'] };

/** A fill, a layer that reads the ground over it, and two fills above that. */
const frame = (top = 'a.png', over: Partial<SceneFrame> = {}): SceneFrame => ({
  size: { w: 40, h: 30 },
  pixelRatio: 1,
  paper: { size: { w: 40, h: 30 }, color: '#ffffff' },
  camera: { x: 0, y: 0, zoom: 1 },
  palette: DefaultPalette,
  layers: [
    { id: 'under', type: 'image', visible: true, state: { file: 'under.png' } },
    { id: 'places', type: 'locations', visible: true, state: { locations: [] } },
    { id: 'fill', type: 'image', visible: true, state: { file: top } },
    { id: 'last', type: 'image', visible: true, state: { file: 'last.png' } },
    { id: 'grid', type: 'hexgrid', visible: false, state: { size: 24, orientation: 'pointy' } },
  ],
  ...over,
});
const env = { size: { w: 40, h: 30 }, grid: { size: 24, orientation: 'pointy' } } as RenderEnv;

/** A context that takes any call; `reads` counts the pixels read back. */
function fakeContext(canvas: object, count: { reads: number }) {
  return new Proxy({ canvas } as Record<string | symbol, unknown>, {
    get: (target, key) => {
      if (key in target) return target[key];
      if (key === 'getImageData')
        return (_x: number, _y: number, w: number, h: number) => {
          count.reads++;
          return { data: new Uint8ClampedArray(w * h * 4) };
        };
      return () => {};
    },
    set: (target, key, value) => {
      target[key] = value;
      return true;
    },
  });
}

function fakeCanvases() {
  const count = { made: 0, reads: 0 };
  vi.stubGlobal(
    'OffscreenCanvas',
    class {
      constructor(
        public width: number,
        public height: number,
      ) {
        count.made++;
      }
      getContext() {
        return fakeContext(this, count);
      }
    },
  );
  return count;
}

beforeAll(() => registerBuiltinLayers());
afterEach(() => vi.unstubAllGlobals());

describe('the ground caches', () => {
  it('reads the paper mask once while the fills and marks hold, whatever the camera', () => {
    const count = fakeCanvases();
    const cache = new GroundCache();
    const ask = (f: SceneFrame) =>
      groundEnv(f, env, cache, groundKey(f, env))!.isDark(0, 0, 10, 10);
    ask(frame('a.png', { ground: marks }));
    ask(frame('a.png', { ground: marks, camera: { x: 5, y: 0, zoom: 3 } }));
    expect(count.reads).toBe(1);
    ask(frame('b.png', { ground: marks }));
    expect(count.reads).toBe(2);
    ask(frame('b.png', { ground: { ...marks, marked: ['sand'] } }));
    expect(count.reads).toBe(3);
    cache.release();
    expect(cache.paper).toBeNull();
  });

  it('gives an unmarked map no key and makes it no canvas', () => {
    const count = fakeCanvases();
    expect(groundKey(frame(), env)).toBe('');
    const canvas = { width: 0, height: 0, getContext: (): unknown => ctx };
    const ctx = fakeContext(canvas, count);
    const backend = new Canvas2DBackend();
    backend.useCache = false;
    backend.init(canvas as unknown as HTMLCanvasElement);
    backend.render(frame());
    backend.render(frame('b.png'));
    expect(count).toEqual({ made: 0, reads: 0 });
  });
});

describe('the prefix cache under a marked ground', () => {
  const strokeAbove = (ground?: SceneFrame['ground']) => {
    const planner = new PrefixPlanner();
    const plan = (top: string) => {
      const f = frame(top, { ground });
      const out = planner.plan(f, 0, groundKey(f, env));
      planner.snapshotTaken();
      return out;
    };
    plan('a.png');
    return [plan('b.png'), plan('c.png')];
  };

  it('keeps no layer that reads the ground while a fill above it changes', () => {
    expect(strokeAbove(marks)).toEqual([
      { reuse: 0, snapshotAt: 1 },
      { reuse: 1, snapshotAt: null },
    ]);
  });

  it('keeps everything below the change on an unmarked map', () => {
    expect(strokeAbove()).toEqual([
      { reuse: 0, snapshotAt: 2 },
      { reuse: 2, snapshotAt: null },
    ]);
  });
});
