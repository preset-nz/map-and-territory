// Epic 36 story 3: hatching a source a coast reads. The marks take the coast's regions and stop
// at its line. The shore is Rust's own (`writes_the_hatch_fixture` in `coast_tests.rs` writes the
// fixture); the frame gives the hatch its regions; the raster is read back pixel by pixel.
import { beforeAll, describe, expect, it } from 'vitest';
import { createFrameBuilder, type FrameRow, type RowSource } from '@/app/scene/frame';
import type { CoastCurve, CoastShape } from '@/layers/adapters/coast';
import type { HatchState } from '@/layers/adapters/hatch';
import * as hatch from '@/layers/hatch-raster';
import type { HatchKernel } from '@/lib/hatch-kernel';
import fixture from './fixtures/hatch-shore.json';
import { expectGolden } from './hatch-golden';
import { plainHashes } from './hatch-plain-cases';
import { testKernel } from './hatch-wasm';

const { buildRaster, updateRaster, renderRect, allocRaster } = hatch;
type Name = keyof typeof fixture.shapes;
const shapes = fixture.shapes as unknown as Record<Name, CoastShape>;
const { sand, grass, brine } = fixture.terrains;

const style = (over: Partial<hatch.RasterStyle>): hatch.RasterStyle => ({
  pattern: 'stipple',
  layers: 1,
  angle: 0,
  spacing: 0.15,
  weight: 1,
  pen: 1,
  crossSize: 1,
  crossAspect: 1,
  jitter: 0.3,
  seed: 1,
  tone: 0.4,
  ...over,
});

/** Every terrain the fixture's coast fills with, each with its own ink so a mark says whose. */
function looks(shape: CoastShape) {
  const ids = [sand, grass, brine] as string[];
  const sea = shape.fills.map((f) => f.terrainId).find((id) => !ids.includes(id))!;
  const styles: Record<string, hatch.RasterStyle> = {
    [sand]: style({ seed: 21 }),
    [grass]: style({ pattern: 'dashes', spacing: 0.2, seed: 22 }),
    [brine]: style({ pattern: 'crosses', spacing: 0.28, angle: 45, seed: 24 }),
    [sea]: style({ pattern: 'lines', spacing: 0.17, seed: 31, pen: 0.7 }),
  };
  const fills: Record<string, string> = {
    [sand]: '#ff0000',
    [grass]: '#00ff00',
    [brine]: '#ff00ff',
    [sea]: '#0000ff',
  };
  return { sea, styles, fills };
}

/** The frame for a hatch over the fixture's source, under the coast `shape`. */
function frameFor(
  shape: CoastShape | undefined,
  cells: Record<string, { terrainId: string }> = fixture.cells,
  excluded: { q: number; r: number }[] = [],
) {
  const rows: Record<string, FrameRow & { path: string }> = {
    m: {
      id: 'm',
      type: 'map',
      path: '/maps/map',
      refs: { palette: { node: 'pal' } },
      orders: { layers: ['p', 'f', 'c', 'h', 'g'] },
    },
    // the coast's terrains, so the frame resolves them to themselves
    pal: {
      id: 'pal',
      type: 'palette',
      path: '/palettes/pal',
      values: {
        terrains: (shape ?? shapes.base).fills.map((f) => ({
          id: f.terrainId,
          name: f.terrainId,
          baseType: 'plains',
          colour: [0.5, 0.5, 0.5, 1],
        })),
      },
    },
    p: { id: 'p', type: 'paper', path: '/maps/map/paper', values: { color: '#ffffff' } },
    f: { id: 'f', type: 'freeform', path: '/maps/map/freeform', orders: { chunks: ['k'] } },
    k: {
      id: 'k',
      type: 'voxel-chunk',
      path: '/maps/map/freeform/0_0',
      values: { voxels: chunkOf(cells) },
    },
    c: { id: 'c', type: 'coast', path: '/maps/map/coast' },
    h: {
      id: 'h',
      type: 'hatch',
      path: '/maps/map/hatch',
      values: { inkShade: 0, density: 1, variation: 0, excluded },
      refs: { source: { node: 'f' } },
    },
    g: { id: 'g', type: 'hexgrid', path: '/maps/map/hexgrid', values: { color: '#000000' } },
  };
  const source: RowSource = {
    node: (id) => rows[id],
    nodeAt: (path) => Object.values(rows).find((r) => r.path === path),
    projection: {
      papers: { m: fixture.paper },
      coast: shape ? { c: { ...shape, source: 'f' } } : {},
    },
  };
  return createFrameBuilder(null).build(source, 'm', fixture.paper, 1)!;
}

function stateFor(...args: Parameters<typeof frameFor>): HatchState {
  return frameFor(...args).layers.find((l) => l.id === 'h')?.state as unknown as HatchState;
}

/** One chunk holding nothing: the source's own cells don't show under a coast. */
function chunkOf(_cells: Record<string, unknown>) {
  return { palette: [], cells: '0*256' };
}

function input(
  shape: CoastShape,
  over: Partial<hatch.RasterInput> = {},
  excluded: { q: number; r: number }[] = [],
): hatch.RasterInput {
  const { styles, fills } = looks(shape);
  return {
    cells: {},
    coast: stateFor(shape, fixture.cells, excluded).coast,
    styles,
    fills,
    hexSize: fixture.hexSize,
    orientation: 'pointy',
    paper: fixture.paper,
    scale: 1,
    inkShade: 0,
    density: 1,
    ...over,
  };
}

/** The curves as polygons, much finer than the mask's. */
function polygons(curves: CoastCurve[], scale: number) {
  return curves.map(({ points: p }) => {
    const out: [number, number][] = [];
    for (let i = 0; i + 7 < p.length; i += 6) {
      for (let k = 0; k < 16; k++) {
        const t = k / 16;
        const u = 1 - t;
        const w = [u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t];
        out.push([
          w.reduce((a, v, n) => a + v * p[i + 2 * n]!, 0) * scale,
          w.reduce((a, v, n) => a + v * p[i + 2 * n + 1]!, 0) * scale,
        ]);
      }
    }
    return out;
  });
}

/** For every pixel: inside (even-odd) at its centre, and how far from the edge, to `reach`. */
function against(curves: CoastCurve[], scale: number, w: number, h: number, reach = 6) {
  const inside = new Uint8Array(w * h);
  const near = new Float32Array(w * h).fill(reach);
  const polys = polygons(curves, scale);
  for (let y = 0; y < h; y++) {
    const xs: number[] = [];
    for (const poly of polys) {
      for (let i = 0; i < poly.length; i++) {
        const a = poly[i]!;
        const b = poly[(i + 1) % poly.length]!;
        if (a[1] > y + 0.5 !== b[1] > y + 0.5) {
          xs.push(a[0] + ((b[0] - a[0]) * (y + 0.5 - a[1])) / (b[1] - a[1]));
        }
      }
    }
    xs.sort((a, b) => a - b);
    for (let k = 0; k + 1 < xs.length; k += 2) {
      for (let x = Math.max(0, Math.ceil(xs[k]! - 0.5)); x < Math.min(w, xs[k + 1]! - 0.5); x++) {
        inside[y * w + x] = 1;
      }
    }
  }
  for (const poly of polys) {
    for (let i = 0; i < poly.length; i++) {
      const a = poly[i]!;
      const b = poly[(i + 1) % poly.length]!;
      for (
        let y = Math.floor(Math.min(a[1], b[1]) - reach);
        y <= Math.max(a[1], b[1]) + reach;
        y++
      ) {
        if (y < 0 || y >= h) continue;
        for (
          let x = Math.floor(Math.min(a[0], b[0]) - reach);
          x <= Math.max(a[0], b[0]) + reach;
          x++
        ) {
          if (x < 0 || x >= w) continue;
          const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
          const t = Math.max(
            0,
            Math.min(1, ((x + 0.5 - a[0]) * dx + (y + 0.5 - a[1]) * dy) / (dx * dx + dy * dy || 1)),
          );
          const d = Math.hypot(x + 0.5 - a[0] - t * dx, y + 0.5 - a[1] - t * dy);
          if (d < near[y * w + x]!) near[y * w + x] = d;
        }
      }
    }
  }
  return { inside, near };
}

const whose = (rgba: Uint8ClampedArray, i: number) => {
  if (rgba[4 * i + 3]! < 64) return null;
  const [r, g, b] = [rgba[4 * i]! > 128, rgba[4 * i + 1]! > 128, rgba[4 * i + 2]! > 128];
  if (r && !g && !b) return 'sand';
  if (!r && g && !b) return 'grass';
  if (r && !g && b) return 'brine';
  if (!r && !g && b) return 'sea';
  return 'mixed';
};

const same = (a: hatch.Raster, b: hatch.Raster) => Buffer.from(a.rgba).equals(Buffer.from(b.rgba));

/** The kernel, counting the pixels of tone it is asked to hatch. */
function counted(kernel: HatchKernel) {
  const count = { px: 0 };
  return {
    count,
    kernel: {
      ...kernel,
      runMarked: (...a: Parameters<HatchKernel['runMarked']>) => {
        count.px += a[1] * a[2];
        return kernel.runMarked(...a);
      },
    } as HatchKernel,
  };
}

let kernel: HatchKernel;
beforeAll(async () => {
  kernel = await testKernel();
});

describe('a hatch with no coast', () => {
  // taken from `hatch-raster.ts` as it was before coasts (8cf911f): the same bytes still
  it('draws the bytes it drew before there were coasts', () => {
    expect(plainHashes(hatch, kernel)).toEqual({
      'pointy 0 built': '8a90e350a8aee3fc',
      'pointy 0 updated': '6ac0bbf736e5a760',
      'pointy 0.5 built': 'da0c88cc5c0052b5',
      'pointy 0.5 updated': 'c485858be3c68ee2',
      'flat 0 built': 'd2d9b2aeb427ba9c',
      'flat 0 updated': '0953352c20dd6bbf',
      'flat 0.5 built': '9d9cdd1574b8da89',
      'flat 0.5 updated': '9a9efc464842f155',
    });
  });

  it('takes nothing from a coast that isn’t drawn', () => {
    expect(stateFor(undefined).coast).toBeUndefined();
    expect(stateFor(shapes.base).coast).toBeDefined();
  });
});

describe('a hatch under a coast', () => {
  for (const [name, scale] of [
    ['base', 1],
    ['base', 2.5],
    ['tight', 1],
    ['loose', 1],
    ['flats', 1],
  ] as const) {
    it(`inks no terrain past its line (${name}, ${scale}x)`, () => {
      const shape = shapes[name];
      const raster = buildRaster(kernel, input(shape, { scale }));
      const { w, h, rgba } = raster;
      const land = against(shape.land.path, scale, w, h);
      const low = against(
        shape.flats.path.length > 0 ? shape.flats.path : shape.land.path,
        scale,
        w,
        h,
      );
      const seen: Record<string, number> = {};
      let past = 0;
      for (let i = 0; i < w * h; i++) {
        const who = whose(rgba, i);
        if (who === null || who === 'mixed') continue;
        seen[who] = (seen[who] ?? 0) + 1;
        // a pixel the line runs through is shared; a whole pixel beyond it takes no mark
        const out = (v: typeof land) => !v.inside[i] && v.near[i]! > 1;
        const within = (v: typeof land) => v.inside[i] && v.near[i]! > 1;
        if (who === 'sand' || who === 'grass') past += out(land) ? 1 : 0;
        else if (who === 'brine') past += out(low) || within(land) ? 1 : 0;
        else past += within(low) ? 1 : 0;
      }
      expect(past).toBe(0);
      expect(seen.sand).toBeGreaterThan(500);
      expect(seen.sea).toBeGreaterThan(500);
      if (name === 'flats') expect(seen.brine).toBeGreaterThan(500);
    });
  }

  it('hatches the spill hexes, so no strip along the line is left bare', () => {
    const shape = shapes.base;
    const raster = buildRaster(kernel, input(shape, { scale: 2 }));
    const { w, h, rgba } = raster;
    const land = against(shape.land.path, 2, w, h, 12);
    const ink = (from: number, to: number) => {
      let inked = 0;
      let all = 0;
      for (let i = 0; i < w * h; i++) {
        // the shore only, not the island or the paper's frame
        if (!land.inside[i] || land.near[i]! < from || land.near[i]! >= to) continue;
        all++;
        if (rgba[4 * i + 3]! > 0) inked++;
      }
      return inked / all;
    };
    expect(ink(1, 8)).toBeGreaterThan(0.85 * ink(11.9, 13));
    // some of the land's hexes were painted as sea: they are lent, and carry land marks
    const cells = fixture.cells as Record<string, { terrainId: string }>;
    const lent = Object.keys(input(shape).coast!.regions[2]).filter(
      (k) => ![sand, grass].includes(cells[k]?.terrainId ?? ''),
    );
    expect(lent.length).toBeGreaterThan(10);
  });

  it('has the coast’s line drawn over its marks, and only there', () => {
    const slots = (shape: CoastShape | undefined) =>
      frameFor(shape).layers.map((l) => (l.pass ? `${l.id}:${l.pass}` : l.id));
    expect(slots(shapes.base)).toEqual(['p', 'f', 'c:fills', 'h', 'c:line', 'g']);
    expect(slots(undefined)).toEqual(['p', 'f', 'c', 'h', 'g']);
  });

  it('takes a hex out of every region', () => {
    const [q, r] = [shapes.base.land.q[5]!, shapes.base.land.r[5]!];
    const all = stateFor(shapes.base).coast!;
    const less = stateFor(shapes.base, fixture.cells, [{ q, r }]).coast!;
    expect(less.key).not.toBe(all.key);
    expect(all.regions[2][`${q},${r}`]).toBeDefined();
    for (const region of less.regions) expect(region[`${q},${r}`]).toBeUndefined();
  });

  const steps: Name[] = ['painted', 'base', 'tight', 'loose', 'flats', 'painted', 'base'];

  // a dozen whole rasters: seconds alone, and more on a busy machine
  it('brought up to date is pixel for pixel a fresh hatch', () => {
    for (const orientation of ['pointy'] as const) {
      const at = (shape: CoastShape) => input(shape, { orientation, scale: 1.5, variation: 0.5 });
      let was = at(shapes.base);
      const whole = buildRaster(kernel, was);
      // a part of the paper, as the zoomed view holds it, drawn in two bands
      const rect = { x: 300, y: 200, w: 900, h: 640 };
      const part = allocRaster(was, rect);
      renderRect(kernel, part, { ...rect, h: 300 }, was);
      renderRect(kernel, part, { ...rect, y: 500, h: 340 }, was);
      for (const name of steps) {
        const next = at(shapes[name]);
        updateRaster(kernel, whole, was.cells, next);
        updateRaster(kernel, part, was.cells, next);
        const fresh = buildRaster(kernel, next);
        expect(same(whole, fresh), name).toBe(true);
        const again = allocRaster(next, rect);
        renderRect(kernel, again, rect, next);
        expect(same(part, again), `${name}, part`).toBe(true);
        was = next;
      }
      // and after a hex is taken out and put back
      const out = [{ q: shapes.base.land.q[40]!, r: shapes.base.land.r[40]! }];
      for (const excluded of [out, []]) {
        const next = input(shapes.base, { scale: 1.5, variation: 0.5 }, excluded);
        updateRaster(kernel, whole, was.cells, next);
        expect(same(whole, buildRaster(kernel, next))).toBe(true);
        was = next;
      }
    }
  }, 30_000);

  it('hatches again only round what changed', () => {
    const { kernel: k, count } = counted(kernel);
    const was = input(shapes.base, { scale: 2 });
    const raster = buildRaster(k, was);
    const full = count.px;

    count.px = 0;
    const dirty = updateRaster(k, raster, was.cells, input(shapes.painted, { scale: 2 }));
    expect(dirty).not.toBeNull();
    expect(count.px).toBeGreaterThan(0);
    expect(count.px).toBeLessThan(full * 0.2);

    // the line alone moving cuts the marks elsewhere and hatches nothing
    const painted = input(shapes.painted, { scale: 2 });
    const moved = {
      ...painted,
      coast: { ...painted.coast!, key: 'moved', land: shapes.tight.land.path },
    };
    count.px = 0;
    expect(updateRaster(k, raster, painted.cells, moved)).not.toBeNull();
    expect(count.px).toBe(0);
    expect(same(raster, buildRaster(kernel, moved))).toBe(true);
  });

  it('matches the golden of a stippled shore', () => {
    const shape = shapes.base;
    const raster = buildRaster(kernel, input(shape, { scale: 1 }));
    const land = against(shape.land.path, 1, raster.w, raster.h);
    const crop = { x: 280, y: 200, w: 300, h: 240 };
    const out = new Uint8ClampedArray(crop.w * crop.h * 4);
    for (let y = 0; y < crop.h; y++) {
      for (let x = 0; x < crop.w; x++) {
        const i = (crop.y + y) * raster.w + crop.x + x;
        const a = raster.rgba[4 * i + 3]! / 255;
        const base = land.inside[i] ? [0xf4, 0xef, 0xd8] : [0xdc, 0xe8, 0xf0];
        for (let c = 0; c < 3; c++) {
          out[(y * crop.w + x) * 4 + c] = Math.round(
            base[c]! * (1 - a) + raster.rgba[4 * i + c]! * a,
          );
        }
        out[(y * crop.w + x) * 4 + 3] = 255;
      }
    }
    expectGolden('hatch-coast-shore', out, crop.w, crop.h);
  });
});
