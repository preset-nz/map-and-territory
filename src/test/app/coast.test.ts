// Epic 36 story 2: what the webview does with a coast. The shape is Rust's (`coast_tests.rs`).
import { describe, expect, it } from 'vitest';
import { createFrameBuilder, type FrameRow, type RowSource } from '@/app/scene/frame';
import type { CoastShape } from '@/layers/adapters/coast';
import { layerKey } from '@/render/keys';

const region = { q: [], r: [], fill: [], path: [] };
const shape: CoastShape = {
  key: 'k1',
  source: 'f',
  fills: [],
  sea: region,
  flats: region,
  land: region,
  line: [],
  again: [],
  width: 2,
};

type Rows = Record<string, FrameRow & { path: string }>;

const rows: Rows = {
  m: {
    id: 'm',
    type: 'map',
    path: '/maps/map',
    orders: { layers: ['p', 'f', 'c', 'g'] },
  },
  p: { id: 'p', type: 'paper', path: '/maps/map/paper', values: { color: '#ffffff' } },
  f: { id: 'f', type: 'freeform', path: '/maps/map/freeform', values: { renderMode: 'paint' } },
  c: { id: 'c', type: 'coast', path: '/maps/map/coast' },
  g: { id: 'g', type: 'hexgrid', path: '/maps/map/hexgrid', values: { color: '#000000' } },
};

const source = (coast: CoastShape | undefined): RowSource => ({
  node: (id) => rows[id],
  nodeAt: (path) => Object.values(rows).find((r) => r.path === path),
  projection: { papers: { m: { w: 200, h: 100 } }, coast: coast ? { c: coast } : {} },
});

const layers = (builder: ReturnType<typeof createFrameBuilder>, from: RowSource, zoom = 1) => {
  const frame = builder.build(from, 'm', { w: 200, h: 100 }, 1, {
    camera: { x: 0, y: 0, zoom },
  });
  const of = (id: string) => frame?.layers.find((l) => l.id === id);
  return { source: of('f')!, coast: of('c')! };
};

describe('a coast and its source', () => {
  const coasted = (state: unknown) => (state as { coasted?: boolean }).coasted === true;

  it('takes the source’s fill while it is drawn, and gives it back when it isn’t', () => {
    const builder = createFrameBuilder(null);
    expect(coasted(layers(builder, source(shape)).source.state)).toBe(true);
    // hidden, or one above it is drawn: Rust derives nothing for it
    expect(coasted(layers(builder, source(undefined)).source.state)).toBe(false);
  });

  it('keeps its key through a pan and zoom, and moves it on a new shape', () => {
    const builder = createFrameBuilder(null);
    const key = (from: RowSource, zoom = 1) =>
      layerKey('coast', layers(builder, from, zoom).coast.state);
    const first = key(source(shape));
    expect(key(source({ ...shape }), 3)).toBe(first);
    expect(key(source({ ...shape, key: 'k2' }))).not.toBe(first);
  });
});
