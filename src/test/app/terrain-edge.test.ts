// Epic 41 story 1: what the webview does with a terrain edge. The shape is Rust's
// (`coast_tests.rs`).
import { describe, expect, it } from 'vitest';
import { createFrameBuilder, type FrameRow, type RowSource } from '@/app/scene/frame';
import { type CoastShape, TerrainEdgeType } from '@/layers/adapters/coast';
import { type HexFloor, HexgridAdapter, type HexgridState } from '@/layers/adapters/hexgrid';

const square = (from: number, to: number) => ({
  closed: true,
  points: [from, from, to, from, to, to, from, to],
});
const empty = { q: [], r: [], fill: [], path: [] };
const shape: CoastShape = {
  key: 'k1',
  source: 'f',
  fills: [],
  sea: { q: [0], r: [0], fill: [0], path: [] },
  flats: empty,
  land: { q: [0], r: [0], fill: [1], path: [square(20, 80)] },
  line: [square(20, 80)],
  again: [],
  width: 6,
  band: [square(10, 90)],
};

type Rows = Record<string, FrameRow & { path: string }>;

const rows: Rows = {
  m: { id: 'm', type: 'map', path: '/maps/map', orders: { layers: ['p', 'f', 'e', 'g'] } },
  p: { id: 'p', type: 'paper', path: '/maps/map/paper', values: { color: '#fafafa' } },
  f: { id: 'f', type: 'freeform', path: '/maps/map/freeform', values: { renderMode: 'paint' } },
  e: { id: 'e', type: 'terrain-edge', path: '/maps/map/terrain-edge' },
  g: { id: 'g', type: 'hexgrid', path: '/maps/map/hexgrid', values: { color: '#000000' } },
};

const layers = (edge: CoastShape | undefined) => {
  const from: RowSource = {
    node: (id) => rows[id],
    nodeAt: (path) => Object.values(rows).find((r) => r.path === path),
    projection: { papers: { m: { w: 100, h: 100 } }, coast: edge ? { e: edge } : {} },
  };
  const frame = createFrameBuilder(null).build(from, 'm', { w: 100, h: 100 }, 1, {
    camera: { x: 0, y: 0, zoom: 1 },
  });
  const of = (id: string) => frame?.layers.find((l) => l.id === id);
  return { source: of('f')!, edge: of('e')!, grid: of('g')! };
};

describe('a terrain edge', () => {
  it('takes the source’s fill while it is drawn', () => {
    const coasted = (state: unknown) => (state as { coasted?: boolean }).coasted === true;
    expect(coasted(layers(shape).source.state)).toBe(true);
    expect(coasted(layers(undefined).source.state)).toBe(false);
  });

  const floored: CoastShape = {
    ...shape,
    floor: { path: [square(23, 77)], q: [0], r: [0], dx: [0], dy: [0] },
  };
  const floorOf = (of: CoastShape | undefined) =>
    (layers(of).grid.state as unknown as { floor?: HexFloor }).floor;

  it('keeps the grid to its floor, and the grid as it was without one', () => {
    expect(floorOf(floored)).toMatchObject({ key: 'k1', q: [0], r: [0] });
    expect(floorOf(undefined)).toBeUndefined();
    // nothing ticked as floor yet: the grid stays over the whole paper
    expect(
      floorOf({ ...floored, floor: { path: [], q: [], r: [], dx: [], dy: [] } }),
    ).toBeUndefined();
  });

  it('moves both layers’ keys on a repaint', () => {
    const keys = (of: CoastShape) => {
      const { edge, grid } = layers(of);
      return [
        TerrainEdgeType.adapter.getInvalidationKey(edge.state as never),
        HexgridAdapter.getInvalidationKey(grid.state as unknown as HexgridState),
      ];
    };
    const [edge, grid] = keys(floored);
    const [edgeAfter, gridAfter] = keys({ ...floored, key: 'k2' });
    expect(edgeAfter).not.toBe(edge);
    expect(gridAfter).not.toBe(grid);
  });

  const drawn = (of: CoastShape, more: { lineOnly?: boolean } = {}) => {
    const calls: string[] = [];
    const ctx = {
      globalAlpha: 1,
      lineWidth: 0,
      strokeStyle: '',
      fillStyle: '',
      lineJoin: '',
      lineCap: '',
      save() {},
      restore() {},
      closePath() {},
      bezierCurveTo() {},
      beginPath() {},
      moveTo() {},
      lineTo() {},
      clip: () => calls.push('clip'),
      fill() {
        calls.push(`fill ${this.fillStyle}`);
      },
      stroke() {
        calls.push(`stroke ${this.lineWidth}`);
      },
    };
    const state = { shape: of, colours: ['#101010', '#a0a0a0'], ink: '#000', paper: '#fafafa' };
    TerrainEdgeType.adapter.drawMain(
      ctx as unknown as CanvasRenderingContext2D,
      { ...state, ...more },
      { size: { w: 100, h: 100 }, grid: { size: 10, orientation: 'pointy' } } as never,
    );
    return calls;
  };
  const hachured = { ...shape, hachures: [20, 50, 12, 50, 2] };

  it('draws outside, band, hachures, floor, wall, in that order', () => {
    expect(drawn(hachured)).toMatchInlineSnapshot(`
      [
        "fill #101010",
        "fill #a0a0a0",
        "fill #fafafa",
        "fill #000",
        "clip",
        "fill #101010",
        "fill #a0a0a0",
        "stroke 6",
      ]
    `);
  });

  it('draws the water marks with the layer, before the wall', () => {
    const wave = { closed: false, points: [0, 0, 1, 1, 2, 1, 3, 0] };
    const marked = drawn({ ...shape, flooded: [wave], strays: [wave] });
    expect(marked.filter((c) => c.startsWith('stroke')).map((c) => c.slice(7))).toEqual([
      '1.7999999999999998',
      '1.7999999999999998',
      '6',
    ]);
  });

  it('keeps the hachures where the source’s image leaves it the line alone', () => {
    expect(drawn(hachured, { lineOnly: true })).toEqual(['fill #000', 'stroke 6']);
  });
});
