import {
  createFrameBuilder,
  defaultMapId,
  type FrameRow,
  type FrameSchema,
  mapToFollow,
  type RowSource,
} from '@/app/scene/frame';
import { DefaultPalette } from '@/palettes/defaults';
import { layerKey } from '@/render/keys';

const schema: FrameSchema = {
  types: [
    {
      name: 'paper',
      values: [
        { key: 'aspect', kind: 'choice' },
        { key: 'color', kind: 'colour' },
      ],
    },
    {
      name: 'hexgrid',
      values: [
        { key: 'size', kind: 'float' },
        { key: 'color', kind: 'colour' },
        { key: 'visible', kind: 'bool' },
      ],
    },
    { name: 'palette', values: [{ key: 'gridLine', kind: 'colour' }] },
  ],
};

function source(
  rows: Record<string, FrameRow & { path: string }>,
  // the drawn shape is Rust's (`print::paper_size`), mirrored with the rows
  projection: unknown = { papers: { m1: { w: 1200, h: 900 } } },
): RowSource {
  const byPath = new Map(Object.values(rows).map((r) => [r.path, r]));
  return { node: (id) => rows[id], nodeAt: (p) => byPath.get(p), projection };
}

function doc(overrides: Partial<Record<string, Partial<FrameRow>>> = {}) {
  const rows: Record<string, FrameRow & { path: string }> = {
    campaign: { id: 'campaign', type: 'campaign', path: '/campaign/campaign' },
    maps: { id: 'maps', type: 'category', path: '/maps', orders: { maps: ['m1', 'm2'] } },
    m1: { id: 'm1', type: 'map', path: '/maps/map', orders: { layers: ['p1', 'g1'] } },
    m2: { id: 'm2', type: 'map', path: '/maps/map-2', orders: { layers: [] } },
    p1: {
      id: 'p1',
      type: 'paper',
      path: '/maps/map/paper',
      values: { aspect: '4:3', color: [1, 1, 1, 1] },
    },
    g1: {
      id: 'g1',
      type: 'hexgrid',
      path: '/maps/map/hexgrid',
      values: { size: 24, color: [0, 0, 0, 0.5], visible: true },
    },
    t1: {
      id: 't1',
      type: 'palette',
      path: '/themes/doom',
      values: {
        gridLine: [1, 0, 0, 1],
        terrains: [
          { baseType: 'forest', name: 'Dead Wood', colour: [0, 0.2, 0, 1] },
          { baseType: 'forest', name: 'Second', colour: [1, 1, 1, 1] },
        ],
      },
    },
  };
  for (const [id, o] of Object.entries(overrides)) rows[id] = { ...rows[id], ...o } as never;
  return rows;
}

const SIZE = { w: 800, h: 600 };

describe('frame from the mirror', () => {
  it('walks the map layers in order, bottom first, with colours as CSS', () => {
    const frame = createFrameBuilder(schema).build(source(doc()), 'm1', SIZE, 2);
    expect(frame.layers.map((l) => l.type)).toEqual(['paper', 'hexgrid']);
    expect(frame.paper).toEqual({ size: { w: 1200, h: 900 }, color: '#ffffff' });
    // the paper's own values don't decide the shape: the projection does
    const standing = createFrameBuilder(schema).build(
      source(doc(), { papers: { m1: { w: 900, h: 1200 } } }),
      'm1',
      SIZE,
      2,
    );
    expect(standing.paper.size).toEqual({ w: 900, h: 1200 });
    expect(frame.layers[1].state).toMatchObject({ size: 24, color: '#00000080' });
    expect(frame.camera).toEqual({ x: 0, y: 0, zoom: 1 });
    expect(frame.pixelRatio).toBe(2);
  });

  it('draws nothing for no map or a missing map', () => {
    const b = createFrameBuilder(schema);
    expect(b.build(source(doc()), null, SIZE, 1)).toBeNull();
    expect(b.build(source(doc()), 'gone', SIZE, 1)).toBeNull();
  });

  it('waits for the projection: no paper size, no frame', () => {
    const b = createFrameBuilder(schema);
    expect(b.build(source(doc(), {}), 'm1', SIZE, 1)).toBeNull();
  });

  it('honours a hidden layer', () => {
    const rows = doc({ g1: { values: { size: 24, visible: false } } });
    const frame = createFrameBuilder(schema).build(source(rows), 'm1', SIZE, 1);
    expect(frame.layers[1].visible).toBe(false);
  });

  it('resolves the palette map first, then campaign, then the fallback', () => {
    const b = createFrameBuilder(schema);
    expect(b.build(source(doc()), 'm1', SIZE, 1).palette).toBe(DefaultPalette);

    const viaCampaign = doc({ campaign: { refs: { palette: { node: 't1' } } } });
    const p = b.build(source(viaCampaign), 'm1', SIZE, 1).palette;
    expect(p?.grid.line).toBe('#ff0000');
    expect(p?.terrains).toEqual([
      { id: '0', baseType: 'forest', fill: '#003300', label: 'Dead Wood' },
      { id: '1', baseType: 'forest', fill: '#ffffff', label: 'Second' },
    ]);

    const own = doc({
      campaign: { refs: { palette: { node: 'missing' } } },
      m1: { refs: { palette: { node: 't1' } } },
    });
    expect(b.build(source(own), 'm1', SIZE, 1).palette?.grid.line).toBe('#ff0000');
  });

  it('keeps an unchanged row’s state object and replaces a changed one', () => {
    const b = createFrameBuilder(schema);
    const rows = doc();
    const first = b.build(source(rows), 'm1', SIZE, 1);
    const again = b.build(source(rows), 'm1', SIZE, 1);
    expect(again.layers[0].state).toBe(first.layers[0].state);
    expect(again.layers[1].state).toBe(first.layers[1].state);

    const patched = { ...rows, g1: { ...rows.g1, values: { size: 32 } } };
    const next = b.build(source(patched), 'm1', SIZE, 1);
    expect(next.layers[0].state).toBe(first.layers[0].state);
    expect(next.layers[1].state).not.toBe(first.layers[1].state);
  });
});

describe('active map', () => {
  it('defaults to the first map in maps order', () => {
    expect(defaultMapId(source(doc()))).toBe('m1');
    expect(defaultMapId(source(doc({ maps: { orders: {} } })))).toBeNull();
  });

  it('follows an undo whose changes all lie under one other map', () => {
    const rows = source(doc());
    const under = (p: string) => ({ path: p });
    expect(mapToFollow([under('/maps/map-2'), under('/maps/map-2/paper')], rows, 'm1')).toBe('m2');
    expect(mapToFollow([under('/maps/map/hexgrid')], rows, 'm1')).toBeNull();
    expect(mapToFollow([under('/maps/map'), under('/maps/map-2')], rows, 'm1')).toBeNull();
    expect(mapToFollow([under('/themes/doom')], rows, 'm1')).toBeNull();
    expect(mapToFollow([], rows, 'm1')).toBeNull();
  });
});

describe('the hexes’ names on the grid’s state', () => {
  const names = (key: string) => ({ key, q: [0], r: [0], name: ['C4'], anchor: 0.62, inset: 0 });
  const projected = (key: string) => ({
    papers: { m1: { w: 1200, h: 900 } },
    coordinates: { m1: names(key) },
    inks: { m1: '#000000' },
  });
  const rows = (coordinates: string) =>
    doc({
      g1: { values: { size: 24, color: [0, 0, 0, 1], visible: true, coordinates } },
      m1: { values: { face: 'serif' } },
    });
  const grid = (b: ReturnType<typeof createFrameBuilder>, s: RowSource) =>
    b.build(s, 'm1', SIZE, 1)!.layers.find((l) => l.type === 'hexgrid')!.state as Record<
      string,
      unknown
    >;

  it('carries the projection’s own names with the map’s face and the grid’s ink', () => {
    const projection = projected('k1');
    const state = grid(createFrameBuilder(schema), source(rows('cells'), projection));
    expect(state.names).toBe(projection.coordinates.m1);
    expect(state.face).toBe('serif');
    expect(state.ink).toBe('#000000');
  });

  it('carries nothing when the map prints none', () => {
    const state = grid(createFrameBuilder(schema), source(rows('none'), projected('k1')));
    expect(state).not.toHaveProperty('names');
    expect(state).not.toHaveProperty('face');
  });

  it('keeps the state and the names while they hold, across commits and pans', () => {
    const builder = createFrameBuilder(schema);
    const r = rows('cells');
    const first = grid(builder, source(r, projected('k1')));
    // a later commit mirrors an equal copy of the names
    expect(grid(builder, source(r, projected('k1')))).toBe(first);
    // the grid's row edited, the names as they were: a new state holding the same names
    const edited = { ...r, g1: { ...r.g1!, values: { ...r.g1!.values } } };
    const second = grid(builder, source(edited, projected('k1')));
    expect(second).not.toBe(first);
    expect(second.names).toBe(first.names);
    expect(grid(builder, source(edited, projected('k2'))).names).not.toBe(first.names);
  });
});

describe('the border on the frame', () => {
  const border = { neat: 24, size: 12, columns: [], rows: [] };
  const names = { key: 'k', q: [0], r: [0], name: ['C4'], anchor: 0.62, inset: 0, border };
  const projection = {
    papers: { m1: { w: 1200, h: 900 } },
    coordinates: { m1: names },
    inks: { m1: '#000000' },
  };
  const rows = (coordinates: string, visible = true) =>
    doc({
      m1: {
        orders: { layers: ['p1', 'l1', 'g1'], furniture: ['title'] },
        values: { face: 'serif' },
      },
      l1: { id: 'l1', type: 'locations', path: '/maps/map/places', values: {}, orders: {} },
      g1: {
        values: { size: 24, color: [0, 0, 0, 1], visible, coordinates, opacity: 0.5 },
      },
      title: { id: 'title', type: 'title', path: '/maps/map/title', values: {} },
    });
  const build = (coordinates: string, visible = true) =>
    createFrameBuilder(schema).build(
      source(rows(coordinates, visible), projection),
      'm1',
      SIZE,
      1,
    )!;
  const entries = (coordinates: string) =>
    build(coordinates).layers.map((l) => `${l.id}${l.pass ? `:${l.pass}` : ''}`);
  const of = (coordinates: string, id: string, pass?: string) =>
    build(coordinates).layers.find((l) => l.id === id && l.pass === pass)!.state as Record<
      string,
      unknown
    >;

  it('is a pass over the map, under the places’ marks and the furniture', () => {
    const plain = ['p1', 'l1', 'g1', 'l1:over-grid', 'title'];
    expect(entries('none')).toEqual(plain);
    expect(entries('cells')).toEqual(plain);
    const bordered = ['p1', 'l1', 'g1', 'g1:over-grid', 'l1:over-grid', 'title'];
    expect(entries('edges')).toEqual(bordered);
    expect(entries('both')).toEqual(bordered);
  });

  it('carries names for the hexes and the border as Coordinates asks', () => {
    expect(of('edges', 'g1')).not.toHaveProperty('names');
    expect(of('cells', 'g1')).not.toHaveProperty('border');
    expect(of('both', 'g1').names).toBe(names);
    expect(of('edges', 'g1').border).toEqual({
      ...border,
      key: 'k',
      inset: 0,
      face: 'serif',
      ink: '#000000',
      paper: '#ffffff',
    });
  });

  it('is paper at full strength, whatever the grid’s opacity', () => {
    expect(of('edges', 'g1', 'over-grid')).toMatchObject({ opacity: 1, blend: 'normal' });
    expect(of('edges', 'g1')).toMatchObject({ opacity: 0.5 });
  });

  it('keeps the furniture and the places’ names inside it, only while it shows', () => {
    expect(of('edges', 'title')).toMatchObject({ clear: 32 });
    expect(of('edges', 'l1')).toMatchObject({ trim: 24 });
    for (const state of [build('cells'), build('edges', false)]) {
      const get = (id: string) => state.layers.find((l) => l.id === id)!.state;
      expect(get('title')).not.toHaveProperty('clear');
      expect(get('l1')).not.toHaveProperty('trim');
    }
  });

  it('changes the grid’s key with every choice', () => {
    const keys = ['none', 'cells', 'edges', 'both'].map((c) => layerKey('hexgrid', of(c, 'g1')));
    expect(new Set(keys).size).toBe(4);
  });
});
