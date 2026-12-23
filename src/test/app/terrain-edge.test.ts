// Epic 41 story 1: what the webview does with a terrain edge. The shape is Rust's
// (`coast_tests.rs`).
import { describe, expect, it } from 'vitest';
import { createFrameBuilder, type FrameRow, type RowSource } from '@/app/scene/frame';
import { type CoastShape, TerrainEdgeType } from '@/layers/adapters/coast';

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
  return { source: of('f')!, edge: of('e')! };
};

describe('a terrain edge', () => {
  it('takes the source’s fill while it is drawn', () => {
    const coasted = (state: unknown) => (state as { coasted?: boolean }).coasted === true;
    expect(coasted(layers(shape).source.state)).toBe(true);
    expect(coasted(layers(undefined).source.state)).toBe(false);
  });

  it('draws the band in the paper’s colour under the floor, and the wall on top', () => {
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
    const state = { shape, colours: ['#101010', '#a0a0a0'], ink: '#000', paper: '#fafafa' };
    TerrainEdgeType.adapter.drawMain(ctx as unknown as CanvasRenderingContext2D, state, {
      size: { w: 100, h: 100 },
      grid: { size: 10, orientation: 'pointy' },
    } as never);
    const band = calls.indexOf('fill #fafafa');
    expect(band).toBeGreaterThan(-1);
    expect(calls.indexOf('clip')).toBeGreaterThan(band);
    expect(calls.at(-1)).toBe('stroke 6');
  });
});
