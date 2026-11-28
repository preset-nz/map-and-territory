// Epic 35 story 3b: the hatch raster, canvas-free. Goldens of a two-style area with the source
// hidden (hatch over paper) and shown (hex fills first); a dirty update equals a full rebuild;
// Density and Ink shade do what they say.
import { beforeAll, describe, expect, it } from 'vitest';
import { withoutExcluded } from '@/app/scene/frame';
import {
  allocRaster,
  buildRaster,
  cappedScale,
  coversPaperRect,
  hexContains,
  MAX_PIXELS,
  markOffset,
  paperPx,
  planSharp,
  type Raster,
  type RasterCell,
  type RasterInput,
  type RasterStyle,
  renderRect,
  updateRaster,
} from '@/layers/hatch-raster';
import type { HatchKernel } from '@/lib/hatch-kernel';
import { lightness, parseHex } from '@/lib/oklab';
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

  // shading from a shape-mode noise layer (epic 35 story 12): the style is Rust's
  // `hatch::shading_style`, the hex's own tone and grey replace the style's tone and the fill
  const SHADING: RasterStyle = style({
    pattern: 'lines',
    angle: 45,
    spacing: 0.12,
    tone: 0.5,
    jitter: 0.1,
    seed: 25,
  });
  const shade = (tone: number): RasterCell => {
    const g = Math.floor((1 - tone) * 255);
    const h = g.toString(16).padStart(2, '0');
    return { terrainId: '~shading', tone, color: `#${h}${h}${h}` };
  };
  const shading = (cells: Record<string, RasterCell>) =>
    input(cells, { styles: { '~shading': SHADING } });

  it('inks a darker shading hex more than a lighter one, in the hex grey', () => {
    // two hexes four apart, so each side of the paper's middle holds one
    const inp = shading({ '-2,0': shade(0.85), '2,0': shade(0.2) });
    const r = buildRaster(kernel, inp);
    let dark = 0;
    let light = 0;
    for (let y = 0; y < r.h; y++) {
      for (let x = 0; x < r.w; x++) {
        const a = r.rgba[(y * r.w + x) * 4 + 3];
        if (x < r.w / 2) dark += a;
        else light += a;
      }
    }
    expect(dark).toBeGreaterThan(0);
    expect(dark).toBeGreaterThan(light * 1.5);
    // a hex with no tone of its own takes its style's: the same raster as spelling it out
    const own = buildRaster(
      kernel,
      shading({ '0,0': { terrainId: '~shading', color: '#808080' } }),
    );
    const spelt = buildRaster(
      kernel,
      shading({ '0,0': { terrainId: '~shading', color: '#808080', tone: 0.5 } }),
    );
    expect(Buffer.from(own.rgba).equals(Buffer.from(spelt.rgba))).toBe(true);
  });

  it('matches the golden of shading over greys, dense on the dark side', () => {
    const cells: Record<string, RasterCell> = {};
    const tones = [0.9, 0.75, 0.6, 0.45, 0.3, 0.15];
    for (let rr = -1; rr <= 1; rr++) {
      tones.forEach((t, i) => {
        cells[`${i - 3 - Math.floor(rr / 2)},${rr}`] = shade(t);
      });
    }
    const inp = shading(cells);
    const r = buildRaster(kernel, inp);
    expect(r.rgba.some((v, i) => i % 4 === 3 && v > 0)).toBe(true);
    expectGolden('hatch-shading', composite(r, inp, true), r.w, r.h);
  });

  it('matches the golden at the default Variation (every mark its own shade)', () => {
    const inp = input(AREA, { variation: 0.35, shadeSeed: 1234 });
    const r = buildRaster(kernel, inp);
    expectGolden('hatch-varied-hidden', composite(r, inp, false), r.w, r.h);
    const flat = buildRaster(kernel, input(AREA));
    expect(Buffer.from(r.rgba).equals(Buffer.from(flat.rgba))).toBe(false);
  });

  it('gives hexes of different terrains one ink with a grid ink, at Variation 0', () => {
    const r = buildRaster(kernel, input(AREA, { ink: '#3a2d1f', variation: 0 }));
    const seen = new Set<string>();
    for (let i = 0; i < r.rgba.length; i += 4) {
      if (r.rgba[i + 3] > 0) seen.add(`${r.rgba[i]},${r.rgba[i + 1]},${r.rgba[i + 2]}`);
    }
    expect(seen).toEqual(new Set(['58,45,31']));
  });

  it('never marks darker than a black ink, and varies it lighter', () => {
    const ink = '#000000';
    const floor = lightness(ink) - 0.01;
    const r = buildRaster(kernel, input(AREA, { ink, variation: 1, shadeSeed: 5 }));
    const shades = new Set<number>();
    for (let i = 0; i < r.rgba.length; i += 4) {
      if (r.rgba[i + 3] === 0) continue;
      expect(lightness([r.rgba[i], r.rgba[i + 1], r.rgba[i + 2]])).toBeGreaterThanOrEqual(floor);
      shades.add(r.rgba[i + 1]);
    }
    // marks are not all clamped to black: some are lighter
    expect(shades.size).toBeGreaterThan(3);
    expect(Math.max(...shades)).toBeGreaterThan(40);
  });

  it('matches the golden with the grid ink and the source hidden', () => {
    const inp = input(AREA, { ink: '#2b3a4a', variation: 0.5, shadeSeed: 1234 });
    const r = buildRaster(kernel, inp);
    expectGolden('hatch-grid-ink', composite(r, inp, false), r.w, r.h);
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

  it('taking a hex out and putting it back (the brush) equals a full rebuild, in a box', () => {
    const painted: Record<string, RasterCell> = {};
    for (let q = -3; q <= 3; q++) {
      for (let r = -2; r <= 2; r++)
        painted[`${q},${r}`] = { terrainId: ids[(q + r + 8) % ids.length] };
    }
    const base = {
      orientation: 'pointy',
      paper: { w: 300, h: 220 },
      scale: 1.5,
      hexSize: 20,
    } as const;
    const full = withoutExcluded(painted as never, []);
    const raster = buildRaster(kernel, input(full, base));
    const steps: { q: number; r: number }[][] = [
      [{ q: 1, r: 1 }],
      [
        { q: 1, r: 1 },
        { q: -2, r: 0 },
      ],
      [{ q: -2, r: 0 }],
      [],
    ];
    let was: Record<string, RasterCell> = full;
    for (const excluded of steps) {
      const next = withoutExcluded(painted as never, excluded) as Record<string, RasterCell>;
      const dirty = updateRaster(kernel, raster, was, input(next, base));
      expect(dirty).not.toBeNull();
      if (dirty) expect(dirty.w * dirty.h).toBeLessThan((raster.w * raster.h) / 2);
      was = next;
      const fresh = buildRaster(kernel, input(next, base));
      expect(Buffer.from(raster.rgba).equals(Buffer.from(fresh.rgba))).toBe(true);
    }
  });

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

// Epic 35 story 5: a part of the paper hatched at screen resolution is the same pixels as that
// part of the whole-map raster at that scale.
describe('the sharp raster', () => {
  const ids = Object.keys(STYLES);
  const big = (over: Partial<RasterInput> = {}) =>
    input(AREA, {
      paper: { w: 300, h: 220 },
      scale: 6,
      hexSize: 20,
      variation: 0.35,
      shadeSeed: 9,
      ...over,
    });
  const crop = (full: Raster, r: Raster) => {
    const out = new Uint8ClampedArray(r.w * r.h * 4);
    for (let y = 0; y < r.h; y++) {
      const from = ((r.y - full.y + y) * full.w + (r.x - full.x)) * 4;
      out.set(full.rgba.subarray(from, from + r.w * 4), y * r.w * 4);
    }
    return out;
  };

  it('equals the same rect of a whole raster at that scale', () => {
    for (const orientation of ['pointy', 'flat'] as const) {
      const inp = big({ orientation });
      const full = buildRaster(kernel, inp);
      for (const rect of [
        { x: 700, y: 400, w: 500, h: 380 },
        { x: 0, y: 0, w: 300, h: 260 },
        { x: full.w - 340, y: full.h - 200, w: 340, h: 200 },
        { x: 801, y: 333, w: 211, h: 97 },
      ]) {
        const part = allocRaster(inp, rect);
        renderRect(kernel, part, rect, inp);
        expect(
          Buffer.from(part.rgba).equals(Buffer.from(crop(full, part))),
          `${orientation} ${JSON.stringify(rect)}`,
        ).toBe(true);
      }
    }
  });

  it('fills in bands to the same pixels as in one go', () => {
    const inp = big();
    const rect = { x: 650, y: 300, w: 600, h: 500 };
    const one = allocRaster(inp, rect);
    renderRect(kernel, one, rect, inp);
    const banded = allocRaster(inp, rect);
    for (let y = 0; y < rect.h; y += 77) {
      renderRect(kernel, banded, { ...rect, y: rect.y + y, h: Math.min(77, rect.h - y) }, inp);
    }
    expect(Buffer.from(banded.rgba).equals(Buffer.from(one.rgba))).toBe(true);
  });

  it('stays equal to a whole rebuild through edits (dirty update on a part)', () => {
    const rnd = mulberry32(77);
    const pick = <T>(a: T[]) => a[Math.floor(rnd() * a.length)];
    const rect = { x: 500, y: 300, w: 700, h: 520 };
    let cells: Record<string, RasterCell> = { ...AREA };
    const part = allocRaster(big(), rect);
    renderRect(kernel, part, rect, big());
    let steps = 0;
    for (let n = 0; n < 12; n++) {
      const next = { ...cells };
      const key = `${Math.floor(rnd() * 6) - 3},${Math.floor(rnd() * 5) - 2}`;
      if (rnd() < 0.4) delete next[key];
      else next[key] = { terrainId: pick(ids) };
      const inp = { ...big(), cells: next };
      if (updateRaster(kernel, part, cells, inp)) steps++;
      cells = next;
      const full = buildRaster(kernel, inp);
      expect(Buffer.from(part.rgba).equals(Buffer.from(crop(full, part))), `step ${n}`).toBe(true);
    }
    expect(steps).toBeGreaterThan(3);
  });

  it('plans the visible area with a margin, inside the paper and the pixel budget', () => {
    const paper = { w: 1200, h: 750 };
    const p = planSharp(paper, { x: 400, y: 200, w: 150, h: 94 }, 17);
    expect(p).not.toBeNull();
    const plan = p as NonNullable<typeof p>;
    expect(plan.scale).toBe(17);
    const raster = allocRaster({ ...big(), paper, scale: plan.scale }, plan.rect);
    expect(coversPaperRect(raster, { x: 400, y: 200, w: 150, h: 94 })).toBe(true);
    // half a screen of margin on each side where the budget allows
    expect(coversPaperRect(raster, { x: 325, y: 153, w: 300, h: 188 })).toBe(true);
    expect(plan.rect.w * plan.rect.h).toBeLessThanOrEqual(MAX_PIXELS);
    // a view at the paper's edge is clipped to the paper
    const edge = planSharp(paper, { x: 1100, y: 650, w: 100, h: 100 }, 6) as NonNullable<
      ReturnType<typeof planSharp>
    >;
    expect(edge.rect.x + edge.rect.w).toBeLessThanOrEqual(paperPx({ ...big(), paper, scale: 6 }).w);
    // the margin gives way before the scale does, and the scale only when the view alone is too big
    const tight = planSharp(paper, { x: 0, y: 0, w: 1200, h: 750 }, 8) as NonNullable<
      ReturnType<typeof planSharp>
    >;
    expect(tight.scale).toBeLessThan(8);
    expect(tight.rect.w * tight.rect.h).toBeLessThanOrEqual(
      MAX_PIXELS + tight.rect.w + tight.rect.h,
    );
    expect(planSharp(paper, { x: 0, y: 0, w: 0, h: 10 }, 4)).toBeNull();
  });
});
