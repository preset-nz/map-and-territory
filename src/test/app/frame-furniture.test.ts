import {
  createFrameBuilder,
  type FrameRow,
  type FrameSchema,
  MUTED_INK_ALPHA,
  type RowSource,
  resolveCompassLabels,
  UNTITLED_MAP,
  withAlpha,
} from '@/app/scene/frame';
import { DefaultPalette } from '@/palettes/defaults';

// The furniture order in the projection (epic 23 story 1): appended after `layers`, with the
// title's words and the grid's ink resolved into its state.

const schema: FrameSchema = {
  types: [
    {
      name: 'paper',
      values: [
        { key: 'aspect', kind: 'choice' },
        { key: 'color', kind: 'colour' },
      ],
    },
    { name: 'hexgrid', values: [{ key: 'color', kind: 'colour' }] },
    { name: 'palette', values: [{ key: 'gridLine', kind: 'colour' }] },
  ],
};

type Rows = Record<string, FrameRow & { path: string }>;

function source(rows: Rows, projection?: unknown): RowSource {
  const byPath = new Map(Object.values(rows).map((r) => [r.path, r]));
  return {
    node: (id) => rows[id],
    nodeAt: (p) => byPath.get(p),
    projection: { papers: { m: { w: 1200, h: 750 } }, ...(projection as object) },
  };
}

function doc(): Rows {
  return {
    campaign: { id: 'campaign', type: 'campaign', path: '/campaign/campaign' },
    maps: { id: 'maps', type: 'category', path: '/maps', orders: { maps: ['m'] } },
    m: {
      id: 'm',
      type: 'map',
      path: '/maps/map',
      values: { name: 'The Sallow Fen' },
      orders: { layers: ['p', 'f', 'g'], furniture: ['t'] },
    },
    p: {
      id: 'p',
      type: 'paper',
      path: '/maps/map/paper',
      values: { aspect: '16:10', color: [0.9, 0.9, 0.85, 1] },
    },
    f: { id: 'f', type: 'freeform', path: '/maps/map/freeform', values: { visible: true } },
    g: {
      id: 'g',
      type: 'hexgrid',
      path: '/maps/map/hexgrid',
      values: { color: [0, 0, 1, 1], usePaletteColor: false, visible: true },
    },
    t: {
      id: 't',
      type: 'title',
      path: '/maps/map/title',
      values: { title: '', visible: true, frame: 'rule' },
    },
  };
}

const SIZE = { w: 800, h: 600 };
const build = (rows: Rows, b = createFrameBuilder(schema)) => b.build(source(rows), 'm', SIZE, 1);
const title = (rows: Rows, b?: ReturnType<typeof createFrameBuilder>) =>
  build(rows, b).layers.find((l) => l.type === 'title')?.state as Record<string, unknown>;

describe('furniture in the frame', () => {
  it('comes after the grid, which stays last of the layers', () => {
    const frame = build(doc());
    expect(frame.layers.map((l) => l.id)).toEqual(['p', 'f', 'g', 't']);
  });

  it('is absent when the map has no furniture order, as an old campaign has', () => {
    const rows = doc();
    rows.m = { ...rows.m, orders: { layers: ['p', 'f', 'g'] } };
    expect(build(rows).layers.map((l) => l.id)).toEqual(['p', 'f', 'g']);
  });

  it('prints the map name when the title is blank', () => {
    expect(title(doc())).toMatchObject({ resolvedTitle: 'The Sallow Fen', titleInk: '#0000ff' });
  });

  it('prints a typed title, and the map keeps its name', () => {
    const rows = doc();
    rows.t = { ...rows.t, values: { ...rows.t.values, title: 'Marches' } };
    expect(title(rows).resolvedTitle).toBe('Marches');
    expect(rows.m.values?.name).toBe('The Sallow Fen');
  });

  it('goes back to the map name when the title is cleared, and follows a rename', () => {
    const b = createFrameBuilder(schema);
    const rows = doc();
    rows.t = { ...rows.t, values: { ...rows.t.values, title: 'Marches' } };
    expect(title(rows, b).resolvedTitle).toBe('Marches');
    rows.t = { ...rows.t, values: { ...rows.t.values, title: '  ' } };
    expect(title(rows, b).resolvedTitle).toBe('The Sallow Fen');
    const before = title(rows, b);
    // a rename is a new map row; the title row is the same one
    rows.m = { ...rows.m, values: { name: 'Drowned Marches' } };
    const after = title(rows, b);
    expect(after.resolvedTitle).toBe('Drowned Marches');
    expect(after).not.toBe(before);
  });

  it('prints "Untitled map" in the muted ink when neither names it', () => {
    const rows = doc();
    rows.m = { ...rows.m, values: { name: '' } };
    const s = title(rows);
    expect(s.resolvedTitle).toBe(UNTITLED_MAP);
    expect(s.titleInk).toBe(withAlpha('#0000ff', MUTED_INK_ALPHA));
    expect(s.titleInk).not.toBe(s.ink);
    // the rule and the other lines keep the full ink
    expect(s.ink).toBe('#0000ff');
  });

  it("takes the grid's ink as drawn: its colour, or the palette's line when it follows it", () => {
    const rows = doc();
    expect(title(rows).ink).toBe('#0000ff');
    rows.g = { ...rows.g, values: { ...rows.g.values, usePaletteColor: true } };
    expect(title(rows).ink).toBe(DefaultPalette.grid.line);
    rows.palette = {
      id: 'palette',
      type: 'palette',
      path: '/themes/doom',
      values: { gridLine: [1, 0, 0, 1] },
    };
    rows.m = { ...rows.m, refs: { palette: { node: 'palette' } } };
    expect(title(rows).ink).toBe('#ff0000');
  });

  it("takes the paper's colour for its backing", () => {
    expect(title(doc()).paper).toBe('#e6e6d9');
  });

  it("follows the map's face and hand while left on map, and keeps its own otherwise", () => {
    const rows = doc();
    // a map without a sheet style yet draws condensed and clean
    expect(title(rows)).toMatchObject({ face: 'condensed', hand: 'clean' });
    rows.m = { ...rows.m, values: { ...rows.m.values, face: 'marker', hand: 'scratched' } };
    rows.t = { ...rows.t, values: { ...rows.t.values, face: 'map', hand: 'map' } };
    expect(title(rows)).toMatchObject({ face: 'marker', hand: 'scratched' });
    rows.t = { ...rows.t, values: { ...rows.t.values, face: 'serif', hand: 'clean' } };
    expect(title(rows)).toMatchObject({ face: 'serif', hand: 'clean' });
  });

  it('redraws when the map changes its hand, though the title row is the same', () => {
    const b = createFrameBuilder(schema);
    const rows = doc();
    const before = title(rows, b);
    rows.m = { ...rows.m, values: { ...rows.m.values, hand: 'drawn' } };
    expect(title(rows, b)).not.toBe(before);
    expect(title(rows, b).hand).toBe('drawn');
  });

  it("seeds its wobble with the node's id", () => {
    expect(title(doc()).seed).toBe('t');
  });

  it('says when the title is the muted stand-in, for a plate to reverse it out', () => {
    expect(title(doc()).titleMuted).toBe(false);
    const rows = doc();
    rows.m = { ...rows.m, values: { name: '' } };
    expect(title(rows).titleMuted).toBe(true);
  });

  it('keeps the same state object while nothing it draws changed', () => {
    const b = createFrameBuilder(schema);
    const rows = doc();
    const first = title(rows, b);
    expect(title(rows, b)).toBe(first);
    // an unrelated layer's change leaves it alone too
    rows.f = { ...rows.f, values: { visible: false } };
    expect(title(rows, b)).toBe(first);
  });
});

describe('withAlpha', () => {
  it('scales a hex colour’s alpha and leaves other colours as they are', () => {
    expect(withAlpha('#112233', 0.5)).toBe('#11223380');
    expect(withAlpha('#11223380', 0.5)).toBe('#11223340');
    expect(withAlpha('red', 0.5)).toBe('red');
  });
});

describe('the compass words', () => {
  const words = (v: Record<string, unknown>) => resolveCompassLabels({ style: 'cross', ...v });

  it('prints nothing at E for north-only, even with an east word typed', () => {
    expect(words({ labels: 'north-only', labelE: 'Dawn' })).toEqual(['N', '', '', '']);
  });

  it('prints a typed north word instead of N, and N again once it is cleared', () => {
    expect(words({ labels: 'cardinal', labelN: 'Throne' })).toEqual(['Throne', 'E', 'S', 'W']);
    expect(words({ labels: 'cardinal', labelN: '  ' })).toEqual(['N', 'E', 'S', 'W']);
    expect(words({ labels: 'cardinal', labelN: '' })).toEqual(['N', 'E', 'S', 'W']);
  });

  it('prints only north on a style that points one way, and nothing for none', () => {
    for (const style of ['mark', 'arrow']) {
      expect(words({ style, labels: 'cardinal', labelW: 'Dusk' })).toEqual(['N', '', '', '']);
    }
    expect(words({ labels: 'none', labelN: 'Throne' })).toEqual(['', '', '', '']);
  });

  it('reach the compass state with the map’s sheet style and the node’s id', () => {
    const rows = doc();
    rows.m = {
      ...rows.m,
      values: { ...rows.m.values, hand: 'scratched' },
      orders: { ...rows.m.orders, furniture: ['t', 'k'] },
    };
    rows.k = {
      id: 'k',
      type: 'compass',
      path: '/maps/map/compass',
      values: { style: 'mark', labels: 'north-only', labelN: 'Throne', face: 'map', hand: 'map' },
    };
    const b = createFrameBuilder(schema);
    const state = () =>
      build(rows, b).layers.find((l) => l.type === 'compass')?.state as Record<string, unknown>;
    const s = state();
    expect(s).toMatchObject({
      resolvedLabels: ['Throne', '', '', ''],
      hand: 'scratched',
      face: 'condensed',
      seed: 'k',
      ink: '#0000ff',
    });
    // the same rows give the same state, so nothing is posted
    expect(state()).toBe(s);
    rows.k = { ...rows.k, values: { ...rows.k.values, labelN: '' } };
    expect(state().resolvedLabels).toEqual(['N', '', '', '']);
  });
});

describe('a hex noise layer in the frame', () => {
  // `resolved` is the terrain id Rust's projection carries for the layer (`noise::terrain_of`)
  const noise = (terrain: string, mode = 'paint', resolved?: string) => {
    const rows = doc();
    rows.n = { id: 'n', type: 'hex-noise', path: '/maps/map/hex-noise', values: { mode, terrain } };
    rows.m = { ...rows.m, orders: { ...rows.m.orders, layers: ['p', 'n', 'f', 'g'] } };
    const carried =
      resolved === undefined
        ? {}
        : { noise: { n: { key: 'k', q: [], r: [], v: [], terrain: resolved } } };
    return createFrameBuilder(schema)
      .build(source(rows, carried), 'm', SIZE, 1)
      .layers.find((l) => l.id === 'n')?.state as Record<string, unknown>;
  };

  it('paints the base type of the terrain the projection resolved for it', () => {
    expect(noise('', 'paint', 'hills').terrain).toBe('hills');
    // whatever the layer's own value says: the frame does not resolve it again
    expect(noise('gone', 'paint', 'hills').terrain).toBe('hills');
  });

  it('leaves shape mode alone', () => {
    expect(noise('hills', 'shape', 'water').terrain).toBe('hills');
  });

  describe('its hexes, derived in Rust', () => {
    const cells = (key: string) => ({ key, q: [0, 1], r: [0, 0], v: [0.25, 0.75] });
    const withCells = (values: Record<string, unknown>, carried?: ReturnType<typeof cells>) => {
      const rows = doc();
      rows.n = { id: 'n', type: 'hex-noise', path: '/maps/map/hex-noise', values };
      rows.m = { ...rows.m, orders: { ...rows.m.orders, layers: ['p', 'n', 'f', 'g'] } };
      const b = createFrameBuilder(schema);
      const state = (c = carried) =>
        b
          .build(source(rows, c ? { noise: { n: c } } : {}), 'm', SIZE, 1)
          .layers.find((l) => l.id === 'n')?.state as Record<string, unknown>;
      return { rows, state };
    };

    it('reach the adapter state, in either mode, from the projection by layer id', () => {
      expect(withCells({ mode: 'shape' }, cells('a')).state().cells).toEqual(cells('a'));
      expect(withCells({ mode: 'paint', terrain: 'hills' }, cells('a')).state().cells).toEqual(
        cells('a'),
      );
    });

    it('are absent before the mirror has the projection', () => {
      expect(withCells({ mode: 'shape' }).state().cells).toBeUndefined();
    });

    it('keep the same cells object while their key holds, and change with it', () => {
      const { state } = withCells({ mode: 'paint', terrain: 'hills' }, cells('a'));
      const first = state();
      // the mirror hands over a new object for the same hexes: the state stays put
      expect(state(cells('a'))).toBe(first);
      const seeded = state(cells('b'));
      expect(seeded).not.toBe(first);
      expect((seeded.cells as { key: string }).key).toBe('b');
    });

    it('are not touched by the layer’s intensity', () => {
      const { rows, state } = withCells({ mode: 'shape', intensity: 1 }, cells('a'));
      const before = state();
      rows.n = { ...rows.n, values: { mode: 'shape', intensity: 0.5 } };
      const after = state(cells('a'));
      expect(after.intensity).toBe(0.5);
      expect(after.cells).toEqual(before.cells);
    });
  });
});
