// Epic 36 story 5: the cliff hachures, as the calls the coast makes on its context. The strokes
// are Rust's own (`writes_the_hatch_fixture` in `coast_tests.rs` writes the fixture).
import { describe, expect, it } from 'vitest';
import { CoastAdapter, type CoastShape } from '@/layers/adapters/coast';
import fixture from './fixtures/hatch-shore.json';

const base = (fixture.shapes as unknown as Record<'base', CoastShape>).base;
const cliffs: CoastShape = { ...base, hachures: fixture.hachures };

const env = {
  size: fixture.paper,
  grid: { size: fixture.hexSize, orientation: 'pointy' },
} as never;

/** A context that writes down what is filled and what is stroked, in order. */
function calls(shape: CoastShape): string[] {
  const out: string[] = [];
  let path: string[] = [];
  const at = (...v: number[]) => v.map((n) => n.toFixed(1)).join(',');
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
    beginPath() {
      path = [];
    },
    moveTo(x: number, y: number) {
      path.push(`M${at(x, y)}`);
    },
    lineTo(x: number, y: number) {
      path.push(`L${at(x, y)}`);
    },
    fill() {
      out.push(`fill ${this.fillStyle} ${path.length / 3} wedges: ${path.slice(0, 9).join(' ')}`);
    },
    stroke() {
      out.push(`stroke ${this.lineWidth.toFixed(2)}`);
    },
  };
  CoastAdapter.drawLine?.(ctx as unknown as CanvasRenderingContext2D, { shape, ink: '#000' }, env);
  return out;
}

describe('a coast’s cliffs', () => {
  it('fills the strokes in the line’s ink, one wedge each, under the coast line', () => {
    const drawn = calls(cliffs);
    expect(drawn[0]).toContain(`${(cliffs.hachures?.length ?? 0) / 5} wedges`);
    expect(drawn).toMatchSnapshot();
  });

  it('draws the coast as before with no strokes', () => {
    expect(calls(base)).toEqual(calls(cliffs).slice(1));
  });
});
