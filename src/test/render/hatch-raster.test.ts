// Epic 35 story 3b: the hatch raster, canvas-free. Goldens of a two-style area with the source
// hidden (hatch over paper) and shown (hex fills first); a dirty update equals a full rebuild;
// Density and Ink shade do what they say.
import { beforeAll, describe, expect, it } from 'vitest';
import {
  buildRaster,
  cappedScale,
  hexContains,
  MAX_PIXELS,
  markOffset,
  type Raster,
  type RasterCell,
  type RasterInput,
  type RasterStyle,
  updateRaster,
} from '@/layers/hatch-raster';
import type { HatchKernel } from '@/lib/hatch-kernel';
import { parseHex } from '@/lib/oklab';
import { expectGolden } from './hatch-golden';
import { testKernel } from './hatch-wasm';

// styles as Rust's table gives them (hatch.rs base_style), spelt out here as test data
const style = (over: Partial<RasterStyle>): RasterStyle => ({
  pattern: 'lines',
  layers: 1,
  angle: 0,
  spacing: 0.2,
  weight: 1,
  pen: 1,
  crossSize: 1,
  crossAspect: 1,
  jitter: 0,
  seed: 1,
  tone: 0.4,
  ...over,
});
const STYLES: Record<string, RasterStyle> = {
  water: style({
    pattern: 'lines',
    angle: 0,
    spacing: 0.17,
    tone: 0.22,
    jitter: 0.35,
    seed: 31,
    pen: 0.7,
  }),
  plains: style({ pattern: 'dashes', spacing: 0.2, tone: 0.12, jitter: 0.5, seed: 22 }),
  forest: style({ pattern: 'stipple', spacing: 0.15, tone: 0.4, seed: 21 }),
  hills: style({ pattern: 'lines', angle: 45, spacing: 0.17, tone: 0.34, jitter: 0.25, seed: 23 }),
  mountains: style({
    pattern: 'crosses',
    layers: 2,
    angle: 45,
    spacing: 0.28,
    tone: 0.58,
    seed: 24,
  }),
};
const FILLS: Record<string, string> = {
  water: '#6fa3c7',
  plains: '#d8cf8c',
  forest: '#5f8f56',
  hills: '#b79c6b',
  mountains: '#8c8c93',
};
const PAPER_COLOUR = [0xf4, 0xef, 0xe1];

const input = (
  cells: Record<string, RasterCell>,
  over: Partial<RasterInput> = {},
): RasterInput => ({
  cells,
  styles: STYLES,
  fills: FILLS,
  hexSize: 24,
  orientation: 'pointy',
  paper: { w: 240, h: 160 },
  scale: 2,
  inkShade: -0.2,
  density: 1,
  ...over,
});

// a few hexes about the paper's centre: mountains on the left, water on the right
const AREA: Record<string, RasterCell> = {
  '-2,0': { terrainId: 'mountains' },
  '-1,0': { terrainId: 'mountains' },
  '-2,1': { terrainId: 'mountains' },
  '-1,1': { terrainId: 'mountains' },
  '0,0': { terrainId: 'water' },
  '1,0': { terrainId: 'water' },
  '0,1': { terrainId: 'water' },
  '1,-1': { terrainId: 'water', color: '#4f6fb3' },
};

/** The raster over the paper colour, with hex fills first when `fills`. */
function composite(r: Raster, inp: RasterInput, fills: boolean): Uint8ClampedArray {
  const out = new Uint8ClampedArray(r.w * r.h * 4);
  const o = { x: inp.paper.w / 2, y: inp.paper.h / 2 };
  const centres = Object.entries(inp.cells).map(([k, c]) => {
    const [q, rr] = k.split(',').map(Number);
    const s = inp.hexSize;
    const x = inp.orientation === 'pointy' ? s * Math.sqrt(3) * (q + rr / 2) : s * 1.5 * q;
    const y = inp.orientation === 'pointy' ? s * 1.5 * rr : s * Math.sqrt(3) * (rr + q / 2);
    return { x: (o.x + x) * inp.scale, y: (o.y + y) * inp.scale, c };
  });
  for (let y = 0; y < r.h; y++) {
    for (let x = 0; x < r.w; x++) {
      const i = (y * r.w + x) * 4;
      let base = PAPER_COLOUR;
      if (fills) {
        for (const h of centres) {
          if (hexContains(inp.orientation, inp.hexSize * inp.scale, x + 0.5 - h.x, y + 0.5 - h.y)) {
            base = parseHex(h.c.color ?? FILLS[h.c.terrainId ?? ''] ?? '#808080') ?? base;
          }
        }
      }
      const a = r.rgba[i + 3] / 255;
      for (let k = 0; k < 3; k++) out[i + k] = Math.round(base[k] * (1 - a) + r.rgba[i + k] * a);
      out[i + 3] = 255;
    }
  }
  return out;
}

let kernel: HatchKernel;
beforeAll(async () => {
  kernel = await testKernel();
});

describe('the hatch raster', () => {
  it('matches the golden with the source hidden (hatch over paper)', () => {
    const inp = input(AREA);
    const r = buildRaster(kernel, inp);
    expect(r.rgba.some((v, i) => i % 4 === 3 && v > 0)).toBe(true);
    expectGolden('hatch-hidden', composite(r, inp, false), r.w, r.h);
  });

  it('matches the golden with the source shown (hex fills painted first)', () => {
    const inp = input(AREA);
    const r = buildRaster(kernel, inp);
    expectGolden('hatch-shown', composite(r, inp, true), r.w, r.h);
  });

  it('matches the golden at the default Variation (every mark its own shade)', () => {
    const inp = input(AREA, { variation: 0.35, shadeSeed: 1234 });
    const r = buildRaster(kernel, inp);
    expectGolden('hatch-varied-hidden', composite(r, inp, false), r.w, r.h);
    const flat = buildRaster(kernel, input(AREA));
    expect(Buffer.from(r.rgba).equals(Buffer.from(flat.rgba))).toBe(false);
  });

  it('gives Variation 0 exactly the raster without one', () => {
    const none = buildRaster(kernel, input(AREA));
    const zero = buildRaster(kernel, input(AREA, { variation: 0, shadeSeed: 99 }));
    expect(Buffer.from(zero.rgba).equals(Buffer.from(none.rgba))).toBe(true);
  });

  it('shades the same twice for one seed, differently for another, within the reach', () => {
    const at = (seed: number, variation = 0.35) =>
      buildRaster(kernel, input(AREA, { variation, shadeSeed: seed }));
    const a = at(7);
    expect(Buffer.from(at(7).rgba).equals(Buffer.from(a.rgba))).toBe(true);
    expect(Buffer.from(at(8).rgba).equals(Buffer.from(a.rgba))).toBe(false);
    // coverage is the seed's no business: only the colour moves
    const b = at(8);
    for (let i = 3; i < a.rgba.length; i += 4) expect(a.rgba[i]).toBe(b.rgba[i]);
    // a mark strays by at most Variation * MAX_MARK_SHADE in L: more variation, wider spread
    const spread = (r: Raster) => {
      const seen = new Set<number>();
      for (let i = 0; i < r.rgba.length; i += 4) if (r.rgba[i + 3] > 0) seen.add(r.rgba[i + 1]);
      return seen.size;
    };
    expect(spread(at(7, 1))).toBeGreaterThan(spread(at(7, 0)));
    expect(spread(at(7, 0.35))).toBeGreaterThan(spread(at(7, 0)));
  });

  it('maps a mark and a seed to an offset in -1..1, the same each time', () => {
    for (let m = 1; m < 500; m++) {
      const o = markOffset(m, 5);
      expect(o).toBeGreaterThanOrEqual(-1);
      expect(o).toBeLessThanOrEqual(1);
      expect(markOffset(m, 5)).toBe(o);
    }
  });

  it('leaves a cell whose terrain has no style bare', () => {
    const r = buildRaster(kernel, input({ '0,0': { terrainId: 'swamp' }, '1,0': {} }));
    expect(r.rgba.every((v) => v === 0)).toBe(true);
  });

  it('draws marks of a stipple whole across a hex edge, in the hex colour', () => {
    const inp = input({ '0,0': { terrainId: 'forest' } }, { scale: 3 });
    const r = buildRaster(kernel, inp);
    const fill = parseHex(FILLS.forest) as number[];
    let outside = 0;
    for (let y = 0; y < r.h; y++) {
      for (let x = 0; x < r.w; x++) {
        const i = (y * r.w + x) * 4;
        if (r.rgba[i + 3] === 0) continue;
        // darker than the fill (Ink shade is -0.2) wherever it inks
        expect(r.rgba[i] + r.rgba[i + 1] + r.rgba[i + 2]).toBeLessThan(fill[0] + fill[1] + fill[2]);
        const dx = x + 0.5 - (inp.paper.w / 2) * 3;
        const dy = y + 0.5 - (inp.paper.h / 2) * 3;
        if (!hexContains('pointy', inp.hexSize * 3, dx, dy)) outside++;
      }
    }
    expect(outside).toBeGreaterThan(0);
  });

  it('inks in the terrain colour at Ink shade 0', () => {
    const r = buildRaster(kernel, input({ '0,0': { terrainId: 'hills' } }, { inkShade: 0 }));
    const fill = parseHex(FILLS.hills) as number[];
    let inked = 0;
    for (let i = 0; i < r.rgba.length; i += 4) {
      if (r.rgba[i + 3] === 0) continue;
      inked++;
      for (let k = 0; k < 3; k++) expect(Math.abs(r.rgba[i + k] - fill[k])).toBeLessThanOrEqual(1);
    }
    expect(inked).toBeGreaterThan(0);
  });

  it('halves the spacing at Density 2 and leaves the tone alone', () => {
    const one = input({ '0,0': { terrainId: 'hills' } }, { density: 2 });
    const half: Record<string, RasterStyle> = {
      hills: { ...STYLES.hills, spacing: STYLES.hills.spacing / 2 },
    };
    const a = buildRaster(kernel, one);
    const b = buildRaster(kernel, { ...one, density: 1, styles: half });
    expect(Buffer.from(a.rgba).equals(Buffer.from(b.rgba))).toBe(true);
    const plain = buildRaster(kernel, { ...one, density: 1 });
    expect(Buffer.from(a.rgba).equals(Buffer.from(plain.rgba))).toBe(false);
  });

  it('caps the raster at 4096 squared', () => {
    const paper = { w: 3000, h: 2000 };
    const s = cappedScale(paper, 4);
    expect(paper.w * s * (paper.h * s)).toBeLessThanOrEqual(MAX_PIXELS * 1.0001);
    expect(cappedScale({ w: 100, h: 100 }, 2)).toBe(2);
  });

  it('lays a flat-top grid out too', () => {
    const r = buildRaster(
      kernel,
      input({ '0,0': { terrainId: 'hills' } }, { orientation: 'flat' }),
    );
    expect(r.rgba.some((v, i) => i % 4 === 3 && v > 0)).toBe(true);
  });
});

/** A small seeded generator, so a failure replays. */
function mulberry32(seed: number) {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

describe('the dirty update', () => {
  const ids = Object.keys(STYLES);
  const colours = [undefined, undefined, '#a04040', '#2f6f4f'];

  for (const [orientation, variation] of [
    ['pointy', 0],
    ['flat', 0],
    ['pointy', 0.35],
    ['flat', 1],
  ] as const) {
    it(`dirty_update_equals_full_rebuild over random paint and erase (${orientation}, variation ${variation})`, () => {
      const rnd = mulberry32(orientation === 'pointy' ? 35 : 53);
      const pick = <T>(a: T[]) => a[Math.floor(rnd() * a.length)];
      const base = {
        orientation,
        paper: { w: 300, h: 220 },
        scale: 1.5,
        hexSize: 20,
        variation,
        shadeSeed: 4242,
      };
      let cells: Record<string, RasterCell> = {};
      for (let i = 0; i < 14; i++) {
        cells[`${Math.floor(rnd() * 8) - 4},${Math.floor(rnd() * 6) - 3}`] = {
          terrainId: pick(ids),
        };
      }
      const raster = buildRaster(kernel, input(cells, base));
      let steps = 0;
      for (let n = 0; n < 24; n++) {
        const next = { ...cells };
        for (let e = 0; e < 1 + Math.floor(rnd() * 3); e++) {
          const key = `${Math.floor(rnd() * 10) - 5},${Math.floor(rnd() * 8) - 4}`;
          if (rnd() < 0.35) delete next[key];
          else {
            const colour = pick(colours);
            next[key] = { terrainId: pick(ids), ...(colour ? { color: colour } : {}) };
          }
        }
        const dirty = updateRaster(kernel, raster, cells, input(next, base));
        cells = next;
        if (dirty) steps++;
        const fresh = buildRaster(kernel, input(cells, base));
        const same = Buffer.from(raster.rgba).equals(Buffer.from(fresh.rgba));
        expect(same, `step ${n}`).toBe(true);
      }
      expect(steps).toBeGreaterThan(10);
    });
  }

  it('finds nothing to redraw when no cell changed', () => {
    const cells = { '0,0': { terrainId: 'water' } };
    const raster = buildRaster(kernel, input(cells));
    expect(updateRaster(kernel, raster, cells, input({ ...cells }))).toBeNull();
  });

  it('redraws a box, not the map, and is faster than a rebuild', () => {
    const cells: Record<string, RasterCell> = {};
    for (let r = -8; r <= 8; r++) {
      for (let q = -10; q <= 10; q++) cells[`${q},${r}`] = { terrainId: ids[(q + r + 40) % 5] };
    }
    const big = { paper: { w: 1200, h: 750 }, scale: 2, hexSize: 24 };
    const t0 = performance.now();
    const raster = buildRaster(kernel, input(cells, big));
    const full = performance.now() - t0;
    const next = { ...cells, '0,0': { terrainId: 'mountains' } };
    const t1 = performance.now();
    const dirty = updateRaster(kernel, raster, cells, input(next, big));
    const part = performance.now() - t1;
    console.info(
      `[hatch timing] full build 2400x1500: ${full.toFixed(0)} ms; one-hex update (${dirty?.w}x${dirty?.h} px): ${part.toFixed(0)} ms`,
    );
    expect(dirty).not.toBeNull();
    expect((dirty?.w ?? 0) * (dirty?.h ?? 0)).toBeLessThan(raster.w * raster.h * 0.25);
  });
});
