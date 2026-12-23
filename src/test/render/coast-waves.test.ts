// Epic 36 story 4: the ripples and the wet sand, as the calls the coast makes on its context. The
// shapes are Rust's own (`writes_the_hatch_fixture` in `coast_tests.rs` writes the fixture).
import { describe, expect, it } from 'vitest';
import { createFrameBuilder, type FrameRow, type RowSource } from '@/app/scene/frame';
import { CoastAdapter, type CoastShape } from '@/layers/adapters/coast';
import fixture from './fixtures/hatch-shore.json';

const shapes = fixture.shapes as unknown as Record<'base' | 'flats' | 'waves', CoastShape>;

/** A context that writes down each stroke: how strong, how wide, and how many lines in it. */
function strokes(draw: (ctx: CanvasRenderingContext2D) => void): string[] {
  const out: string[] = [];
  let lines = 0;
  const ctx = {
    globalAlpha: 1,
    lineWidth: 0,
    strokeStyle: '',
    fillStyle: '',
    lineJoin: '',
    lineCap: '',
    save() {},
    restore() {},
    clip() {},
    fill() {},
    rect() {},
    closePath() {},
    bezierCurveTo() {},
    lineTo() {},
    beginPath() {
      lines = 0;
    },
    moveTo() {
      lines++;
    },
    stroke() {
      out.push(`${this.globalAlpha.toFixed(2)} ${this.lineWidth.toFixed(2)} x${lines}`);
    },
  };
  draw(ctx as unknown as CanvasRenderingContext2D);
  // the adapter leaves the layer's own strength as it found it
  expect(ctx.globalAlpha).toBe(1);
  return out;
}

const env = {
  size: fixture.paper,
  grid: { size: fixture.hexSize, orientation: 'pointy' },
} as never;
const line = (shape: CoastShape) =>
  strokes((ctx) => CoastAdapter.drawLine?.(ctx, { shape, ink: '#000' }, env));

describe('a coast’s waves and wet sand', () => {
  it('strokes four ripples, each fainter, then the high water and the dashes, under the coast', () => {
    expect(line(shapes.waves)).toMatchSnapshot();
  });

  it('keeps the wet sand with no waves, and draws the line alone with neither', () => {
    expect(line(shapes.flats)).toMatchSnapshot();
    const { base } = shapes;
    expect(base.ripples ?? base.tide ?? base.broken).toBeUndefined();
    expect(line(base)).toEqual([`1.00 ${base.width.toFixed(2)} x${base.line.length}`]);
  });

  it('draws them with the line, over a hatch and never under it', () => {
    const fills = strokes((ctx) =>
      CoastAdapter.drawFills?.(ctx, { shape: shapes.waves, ink: '#000', colours: [] }, env),
    );
    expect(fills).toEqual([]);
    const row = (id: string, type: string, more: Partial<FrameRow> = {}) => ({
      id,
      type,
      path: `/maps/map/${id}`,
      ...more,
    });
    const source = { source: { node: 'f' } } as unknown as FrameRow['refs'];
    for (const hatched of [false, true]) {
      const list = [
        row('p', 'paper', { values: { color: '#ffffff' } }),
        row('f', 'freeform', { values: { renderMode: 'paint' } }),
        row('c', 'coast'),
        ...(hatched ? [row('h', 'hatch', { refs: source })] : []),
        row('g', 'hexgrid', { values: { color: '#000000' } }),
      ];
      const rows: Record<string, FrameRow & { path: string }> = Object.fromEntries(
        [{ id: 'm', type: 'map', path: '/maps/map', orders: { layers: list.map((l) => l.id) } }]
          .concat(list as never)
          .map((r) => [r.id, r]),
      );
      const from: RowSource = {
        node: (id) => rows[id],
        nodeAt: (path) => Object.values(rows).find((r) => r.path === path),
        projection: {
          papers: { m: fixture.paper },
          coast: { c: { ...shapes.waves, source: 'f' } },
        },
      };
      const frame = createFrameBuilder(null).build(from, 'm', fixture.paper, 1);
      const drawn = frame?.layers
        .filter((l) => l.id === 'c' || l.id === 'h')
        .map((l) => (l.pass ? `${l.id}:${l.pass}` : l.id));
      expect(drawn).toEqual(hatched ? ['c:fills', 'h', 'c:line'] : ['c']);
    }
  });
});
