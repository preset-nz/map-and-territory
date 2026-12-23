// Epic 35 story 3b: what the frame gives a hatch layer: its source's cells, the projection's
// style table for the map's palette, the fills for the ink. The rules are Rust's; the frame looks
// them up and keeps the state object while none of them moved.
import {
  createFrameBuilder,
  type FrameRow,
  type FrameSchema,
  type RowSource,
} from '@/app/scene/frame';
import type { HatchStyles } from '@/layers/adapters/hatch';
import { buildRaster, type RasterInput, type RasterStyle } from '@/layers/hatch-raster';
import { layerKey } from '@/render/keys';
import { expectGolden } from '../render/hatch-golden';
import { testKernel } from '../render/hatch-wasm';

const schema: FrameSchema = {
  types: [
    { name: 'paper', values: [{ key: 'color', kind: 'colour' }] },
    { name: 'palette', values: [{ key: 'gridLine', kind: 'colour' }] },
    { name: 'hexgrid', values: [{ key: 'color', kind: 'colour' }] },
  ],
};

type Rows = Record<string, FrameRow & { path: string }>;

const style = (pattern: string) => ({
  pattern,
  layers: 1,
  angle: 0,
  spacing: 0.2,
  weight: 1,
  pen: 1,
  crossSize: 1,
  crossAspect: 1,
  jitter: 0,
  seed: 1,
  tone: 0.3,
});

const table = (): HatchStyles =>
  ({ pal: { bog: style('stipple'), water: style('lines') } }) as unknown as HatchStyles;

function doc(): Rows {
  return {
    campaign: { id: 'campaign', type: 'campaign', path: '/campaign/campaign' },
    maps: { id: 'maps', type: 'category', path: '/maps', orders: { maps: ['m'] } },
    pal: {
      id: 'pal',
      type: 'palette',
      path: '/palettes/pal',
      values: {
        terrains: [
          { id: 'bog', name: 'Bog', baseType: 'forest', colour: [0.2, 0.4, 0.2, 1] },
          { id: 'water', name: 'Water', baseType: 'water', colour: [0.2, 0.3, 0.8, 1] },
        ],
      },
    },
    m: {
      id: 'm',
      type: 'map',
      path: '/maps/map',
      values: { name: 'The Sallow Fen' },
      refs: { palette: { node: 'pal' } },
      orders: { layers: ['p', 'f', 'h', 'g'] },
    },
    p: { id: 'p', type: 'paper', path: '/maps/map/paper', values: { color: [1, 1, 1, 1] } },
    g: {
      id: 'g',
      type: 'hexgrid',
      path: '/maps/map/hexgrid',
      values: { size: 24, orientation: 'pointy', usePaletteColor: true },
    },
    f: {
      id: 'f',
      type: 'freeform',
      path: '/maps/map/freeform',
      values: { visible: true, opacity: 1 },
      orders: { chunks: ['c'] },
    },
    c: {
      id: 'c',
      type: 'chunk',
      path: '/maps/map/freeform/0_0',
      values: { voxels: { palette: [{ terrainId: 'bog' }], cells: '1 1 0*254' } },
    },
    h: {
      id: 'h',
      type: 'hatch',
      path: '/maps/map/hatch',
      values: { visible: true, inkShade: -0.2, density: 1 },
      refs: { source: { node: 'f' } },
    },
  };
}

const source = (
  rows: Rows,
  hatch: HatchStyles = table(),
  noise?: Record<string, unknown>,
): RowSource => {
  const byPath = new Map(Object.values(rows).map((r) => [r.path, r]));
  return {
    node: (id) => rows[id],
    nodeAt: (p) => byPath.get(p),
    projection: { papers: { m: { w: 1200, h: 750 } }, hatch, noise },
  };
};

const SIZE = { w: 800, h: 600 };
const hatchOf = (frame: ReturnType<ReturnType<typeof createFrameBuilder>['build']>) =>
  frame.layers.find((l) => l.type === 'hatch')?.state as Record<string, unknown>;

describe('a hatch layer in the frame', () => {
  it("carries its source layer's cells, the palette's styles and the fills", () => {
    const state = hatchOf(createFrameBuilder(schema).build(source(doc()), 'm', SIZE, 1));
    expect(Object.keys(state.cells as object).sort()).toEqual(['0,0', '1,0']);
    expect((state.cells as Record<string, { terrainId: string }>)['0,0'].terrainId).toBe('bog');
    expect(Object.keys(state.styles as object)).toEqual(['bog', 'water']);
    const fills = state.fills as Record<string, string>;
    expect(fills.bog).toMatch(/^#/);
    // the plains a cell the palette can't resolve is inked in
    expect(fills.plains).toBeDefined();
    expect(state.seed).toBe('h');
    expect(state.inkShade).toBe(-0.2);
  });

  it('hatches a cell as the terrain its fill resolves to', () => {
    const rows = doc();
    const palette = [
      { terrainId: 'mire', baseType: 'water' },
      { terrainId: 'gone', baseType: 'hills' },
    ];
    rows.c = { ...rows.c, values: { voxels: { palette, cells: '1 2 0*254' } } };
    // what Rust's table says those two stand for in this palette (`terrain.rs`)
    const base = source(rows);
    const stands = { pal: { 'mire|water': 'water', 'gone|hills': 'plains' } };
    const told = { ...base, projection: { ...(base.projection as object), stands } };
    const state = hatchOf(createFrameBuilder(schema).build(told, 'm', SIZE, 1));
    const cells = state.cells as Record<string, { terrainId: string }>;
    // no `mire` here: the first water terrain. No hills and no plains: the plains marks.
    expect([cells['0,0'].terrainId, cells['1,0'].terrainId]).toEqual(['water', 'plains']);
  });

  it("carries the grid's ink, and a new state when the grid's colour changes", () => {
    const rows = doc();
    rows.m.orders = { layers: ['p', 'f', 'h', 'g'] };
    rows.g = {
      id: 'g',
      type: 'hexgrid',
      path: '/maps/map/hexgrid',
      values: { usePaletteColor: false, color: [0, 0, 1, 1] },
    };
    const b = createFrameBuilder(schema);
    // Rust resolves the ink (`print::grid_ink`); the frame reads it from the projection
    const inked = (ink: string): RowSource => {
      const s = source(rows);
      return { ...s, projection: { ...(s.projection as object), inks: { m: ink } } };
    };
    const a = hatchOf(b.build(inked('#0000ff'), 'm', SIZE, 1));
    expect(a.gridInk).toMatch(/^#0000ff/i);
    expect(hatchOf(b.build(inked('#0000ff'), 'm', SIZE, 1))).toBe(a);
    const c = hatchOf(b.build(inked('#ff0000'), 'm', SIZE, 1));
    expect(c).not.toBe(a);
    expect(c.gridInk).toMatch(/^#ff0000/i);
  });

  it('has no cells when its source is gone, and keeps one state for it', () => {
    const rows = doc();
    delete rows.f;
    rows.m.orders = { layers: ['p', 'h', 'g'] };
    const b = createFrameBuilder(schema);
    const a = hatchOf(b.build(source(rows), 'm', SIZE, 1));
    expect(a.cells).toEqual({});
    expect(hatchOf(b.build(source(rows), 'm', SIZE, 1))).toBe(a);
  });

  it('keeps its state object across an unrelated row change and a new projection object', () => {
    const rows = doc();
    const b = createFrameBuilder(schema);
    const first = hatchOf(b.build(source(rows), 'm', SIZE, 1));
    const renamed = { ...rows, m: { ...rows.m, values: { name: 'Other' } } };
    const second = hatchOf(b.build(source(renamed, table()), 'm', SIZE, 1));
    expect(second).toBe(first);
  });

  it('changes its key on a source paint, not on a source opacity change', () => {
    const rows = doc();
    const b = createFrameBuilder(schema);
    const key = (r: Rows) => layerKey('hatch', hatchOf(b.build(source(r), 'm', SIZE, 1)));
    const before = key(rows);
    const faded = { ...rows, f: { ...rows.f, values: { visible: true, opacity: 0.4 } } };
    expect(key(faded)).toBe(before);
    const hidden = { ...rows, f: { ...rows.f, values: { visible: false, opacity: 1 } } };
    expect(key(hidden)).toBe(before);
    const painted = {
      ...rows,
      c: {
        ...rows.c,
        values: { voxels: { palette: [{ terrainId: 'water' }], cells: '1 1 0*254' } },
      },
    };
    expect(key(painted)).not.toBe(before);
  });

  it('changes its key when the style table changes', () => {
    const rows = doc();
    const b = createFrameBuilder(schema);
    const a = layerKey('hatch', hatchOf(b.build(source(rows), 'm', SIZE, 1)));
    const t = table();
    t.pal.bog.angle = 15;
    const c = layerKey('hatch', hatchOf(b.build(source(rows, t), 'm', SIZE, 1)));
    expect(c).not.toBe(a);
  });

  describe('the hexes the brush took out', () => {
    const excl = (rows: Rows, hexes: { q: number; r: number }[]): Rows => ({
      ...rows,
      h: { ...rows.h, values: { ...rows.h.values, excluded: hexes } },
    });
    const keys = (rows: Rows, b = createFrameBuilder(schema)) =>
      Object.keys(hatchOf(b.build(source(rows), 'm', SIZE, 1)).cells as object).sort();

    it('leaves excluded hexes out of the cells, and the source layer keeps them', () => {
      const rows = excl(doc(), [{ q: 1, r: 0 }]);
      const frame = createFrameBuilder(schema).build(source(rows), 'm', SIZE, 1);
      expect(Object.keys(hatchOf(frame).cells as object)).toEqual(['0,0']);
      const freeform = frame.layers.find((l) => l.type === 'freeform')?.state as { cells: object };
      expect(Object.keys(freeform.cells).sort()).toEqual(['0,0', '1,0']);
    });

    it('hatches a hex again once it is included, and ignores an excluded hex nothing is painted on', () => {
      const rows = doc();
      expect(keys(excl(rows, [{ q: 9, r: 9 }]))).toEqual(['0,0', '1,0']);
      expect(keys(excl(rows, []))).toEqual(['0,0', '1,0']);
    });

    it('passes the source cells on untouched while nothing is excluded', () => {
      const b = createFrameBuilder(schema);
      const frame = b.build(source(doc()), 'm', SIZE, 1);
      const freeform = frame.layers.find((l) => l.type === 'freeform')?.state as { cells: object };
      expect(hatchOf(frame).cells).toBe(freeform.cells);
    });

    it('changes its key when a hex is taken out and when it is put back', () => {
      const rows = doc();
      const b = createFrameBuilder(schema);
      const key = (r: Rows) => layerKey('hatch', hatchOf(b.build(source(r), 'm', SIZE, 1)));
      const all = key(rows);
      const out = key(excl(rows, [{ q: 1, r: 0 }]));
      expect(out).not.toBe(all);
      expect(key(excl(rows, []))).toBe(all);
    });

    it('keeps one state object while neither the source nor the list moved', () => {
      const rows = excl(doc(), [{ q: 1, r: 0 }]);
      const b = createFrameBuilder(schema);
      const first = hatchOf(b.build(source(rows), 'm', SIZE, 1));
      expect(hatchOf(b.build(source(rows), 'm', SIZE, 1))).toBe(first);
      const renamed = { ...rows, m: { ...rows.m, values: { name: 'Other' } } };
      expect(hatchOf(b.build(source(renamed), 'm', SIZE, 1))).toBe(first);
    });

    it('keeps excluded hexes out when the source is repainted', () => {
      const rows = excl(doc(), [{ q: 0, r: 0 }]);
      const repainted = {
        ...rows,
        c: {
          ...rows.c,
          values: { voxels: { palette: [{ terrainId: 'water' }], cells: '1 1 0*254' } },
        },
      };
      const b = createFrameBuilder(schema);
      expect(keys(rows, b)).toEqual(['1,0']);
      expect(keys(repainted, b)).toEqual(['1,0']);
    });
  });
});

// Epic 35 story 7: a disconnected hatch layer has no `source` and chunks of its own
describe('a disconnected hatch layer in the frame', () => {
  /** The doc as Disconnect leaves it: the source's chunk copied under the layer, no source. */
  function disconnected(): Rows {
    const rows = doc();
    rows.h = {
      ...rows.h,
      refs: {},
      orders: { chunks: ['hc'] },
    };
    rows.hc = {
      id: 'hc',
      type: 'chunk',
      path: '/maps/map/hatch/0_0',
      values: { voxels: rows.c.values?.voxels },
    };
    return rows;
  }

  it('reads the cells of its own chunks', () => {
    const state = hatchOf(createFrameBuilder(schema).build(source(disconnected()), 'm', SIZE, 1));
    expect(Object.keys(state.cells as object).sort()).toEqual(['0,0', '1,0']);
    expect((state.cells as Record<string, { terrainId: string }>)['1,0'].terrainId).toBe('bog');
  });

  it('is untouched by its old source being painted, hidden or deleted', () => {
    const rows = disconnected();
    const b = createFrameBuilder(schema);
    const first = hatchOf(b.build(source(rows), 'm', SIZE, 1));
    const repainted = {
      ...rows,
      f: { ...rows.f, values: { visible: false, opacity: 0.2 } },
      c: { ...rows.c, values: { voxels: { palette: [{ terrainId: 'water' }], cells: '1 0*255' } } },
    };
    expect(hatchOf(b.build(source(repainted), 'm', SIZE, 1))).toBe(first);
    const gone = { ...rows };
    delete gone.f;
    delete gone.c;
    gone.m = { ...rows.m, orders: { layers: ['p', 'h', 'g'] } };
    expect(hatchOf(b.build(source(gone), 'm', SIZE, 1))).toBe(first);
  });

  it('follows a change to its own chunks', () => {
    const rows = disconnected();
    const b = createFrameBuilder(schema);
    const first = hatchOf(b.build(source(rows), 'm', SIZE, 1));
    const painted = {
      ...rows,
      hc: {
        ...rows.hc,
        values: { voxels: { palette: [{ terrainId: 'water' }], cells: '1 1 1 0*253' } },
      },
    };
    const next = hatchOf(b.build(source(painted), 'm', SIZE, 1));
    expect(next).not.toBe(first);
    expect(Object.keys(next.cells as object).sort()).toEqual(['0,0', '1,0', '2,0']);
  });

  it("draws the same raster as the linked layer did before the source's edit", async () => {
    const kernel = await testKernel();
    const raster = (rows: Rows): Uint8ClampedArray => {
      const state = hatchOf(createFrameBuilder(schema).build(source(rows), 'm', SIZE, 1));
      const inp: RasterInput = {
        cells: state.cells as RasterInput['cells'],
        styles: state.styles as Record<string, RasterStyle>,
        fills: state.fills as Record<string, string>,
        hexSize: 24,
        orientation: 'pointy',
        paper: { w: 240, h: 160 },
        scale: 2,
        inkShade: -0.2,
        density: 1,
        variation: 0.35,
        shadeSeed: 7,
      };
      return buildRaster(kernel, inp).rgba;
    };
    const linked = raster(doc());
    expect(linked.some((v) => v !== 0)).toBe(true);
    const after = raster(disconnected());
    expect(after).toEqual(linked);
    // and the source repainted afterwards leaves the disconnected raster where it was
    const edited = disconnected();
    edited.c = {
      ...edited.c,
      values: { voxels: { palette: [{ terrainId: 'water' }], cells: '1 0*255' } },
    };
    expect(raster(edited)).toEqual(linked);
  });
});

// Epic 35 story 11b: a Hex Noise layer as the source reads the projection's hexes
const state_ = (rows: Rows, noise: unknown, b = createFrameBuilder(schema)) =>
  hatchOf(b.build(source(rows, table(), { n: noise }), 'm', SIZE, 1));

describe('a hatch layer over a hex noise layer in the frame', () => {
  // a different key is a different set of hexes: here the key is its first hex's column
  const cells = (key: string, terrain = 'bog') => ({
    key,
    q: [key === 'a' ? 0 : 5, 1, -2],
    r: [0, 0, 3],
    v: [0.2, 0.5, 0.9],
    terrain,
  });
  function noiseDoc(mode = 'paint'): Rows {
    const rows = doc();
    delete rows.f;
    delete rows.c;
    rows.n = {
      id: 'n',
      type: 'hex-noise',
      path: '/maps/map/hex-noise',
      values: { mode, terrain: '' },
    };
    rows.m.orders = { layers: ['p', 'n', 'h', 'g'] };
    rows.h = { ...rows.h, refs: { source: { node: 'n' } } };
    return rows;
  }
  const state = state_;

  it("hatches the projection's hexes in the terrain Rust resolved", () => {
    const s = state(noiseDoc(), cells('a', 'water'));
    expect(s.cells).toEqual({
      '0,0': { terrainId: 'water' },
      '1,0': { terrainId: 'water' },
      '-2,3': { terrainId: 'water' },
    });
  });

  it('hatches nothing before the projection arrives', () => {
    expect(state(noiseDoc(), undefined).cells).toEqual({});
    expect(state(noiseDoc('shape'), undefined).cells).toEqual({});
  });

  // shape mode as Rust carries it: the shading key, and each hex's tone and grey
  const shaded = (key: string, shadeKey = '1') => ({
    key,
    q: [0, 1, -2],
    r: [0, 0, 3],
    v: [0.2, 0.5, 0.9],
    terrain: '~shading',
    tone: [0.8, 0.5, 0.1],
    grey: [51, 127, 229],
    shadeKey,
  });

  it("shades a shape-mode noise layer's hexes: Rust's key, each hex's tone, its grey as colour", () => {
    expect(state(noiseDoc('shape'), shaded('a')).cells).toEqual({
      '0,0': { terrainId: '~shading', tone: 0.8, color: '#333333' },
      '1,0': { terrainId: '~shading', tone: 0.5, color: '#7f7f7f' },
      '-2,3': { terrainId: '~shading', tone: 0.1, color: '#e5e5e5' },
    });
  });

  it('keeps the shading cells while the key and the tone hold, and re-shades when either moves', () => {
    const rows = noiseDoc('shape');
    const b = createFrameBuilder(schema);
    const first = state(rows, shaded('a'), b);
    expect(state(rows, shaded('a'), b)).toBe(first);
    const dimmer = state(rows, shaded('a', '0.5'), b);
    expect(dimmer.cells).not.toBe(first.cells);
    expect(state(rows, shaded('b', '0.5'), b).cells).not.toBe(dimmer.cells);
  });

  it('inks a darker hex more than a lighter one, and the tone is part of the key', () => {
    const light = state(noiseDoc('shape'), shaded('a'));
    const darker = state(noiseDoc('shape'), {
      ...shaded('a'),
      tone: [0.9, 0.5, 0.1],
    });
    expect(layerKey('hatch', darker)).not.toBe(layerKey('hatch', light));
  });

  it('keeps the same cells while the noise key and terrain hold, and re-hatches when they move', () => {
    const rows = noiseDoc();
    const b = createFrameBuilder(schema);
    const first = state(rows, cells('a'), b);
    // the mirror hands over a new object for the same hexes
    expect(state(rows, cells('a'), b)).toBe(first);
    const reseeded = state(rows, cells('b'), b);
    expect(reseeded).not.toBe(first);
    expect(reseeded.cells).not.toBe(first.cells);
    expect(layerKey('hatch', reseeded)).not.toBe(layerKey('hatch', first));
    const retargeted = state(rows, cells('b', 'water'), b);
    expect(retargeted.cells).not.toBe(reseeded.cells);
  });

  it('leaves excluded hexes out', () => {
    const rows = noiseDoc();
    rows.h = { ...rows.h, values: { ...rows.h.values, excluded: [{ q: 1, r: 0 }] } };
    expect(Object.keys(state(rows, cells('a')).cells as object).sort()).toEqual(['-2,3', '0,0']);
  });

  it('matches the golden of the hatching over a noise layer, with the source hidden', async () => {
    const kernel = await testKernel();
    // the hexes a paint-mode noise layer might cover: a patch about the middle of the paper, in
    // axial coordinates as Rust gives them
    const patch = (skip: number) => {
      const q: number[] = [];
      const r: number[] = [];
      for (let rr = -2; rr <= 2; rr++) {
        for (let qq = -3; qq <= 3; qq++) {
          if (Math.abs(qq) + Math.abs(rr) + Math.abs(-qq - rr) > 6 || (qq + rr * 3) % 5 === skip) {
            continue;
          }
          q.push(qq);
          r.push(rr);
        }
      }
      return { key: `k${skip}`, q, r, v: q.map(() => 0.5), terrain: 'water' };
    };
    const raster = (noise: unknown) => {
      const state = state_(noiseDoc(), noise);
      const inp: RasterInput = {
        cells: state.cells as RasterInput['cells'],
        styles: state.styles as Record<string, RasterStyle>,
        fills: state.fills as Record<string, string>,
        hexSize: 24,
        orientation: 'pointy',
        paper: { w: 240, h: 160 },
        scale: 2,
        inkShade: -0.2,
        density: 1,
        variation: 0.35,
        shadeSeed: 7,
      };
      return buildRaster(kernel, inp);
    };
    const a = raster(patch(0));
    expect(a.rgba.some((v, i) => i % 4 === 3 && v > 0)).toBe(true);
    // over the paper's colour, so the golden is the hatching alone
    const over = new Uint8ClampedArray(a.rgba.length);
    for (let i = 0; i < over.length; i += 4) {
      const al = a.rgba[i + 3] / 255;
      const paper = [0xf4, 0xef, 0xe1];
      for (let k = 0; k < 3; k++)
        over[i + k] = Math.round(paper[k] * (1 - al) + a.rgba[i + k] * al);
      over[i + 3] = 255;
    }
    expectGolden('hatch-over-noise', over, a.w, a.h);
    // another seed covers other hexes, so the hatching changes
    expect(Buffer.from(raster(patch(1)).rgba).equals(Buffer.from(a.rgba))).toBe(false);
  });
});
