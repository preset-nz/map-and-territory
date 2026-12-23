import { describe, expect, it, vi } from 'vitest';
import {
  type HexBorder,
  HexgridAdapter,
  type HexgridState,
  labelStep,
} from '@/layers/adapters/hexgrid';
import { titleBox } from '@/layers/adapters/title';
import type { RenderEnv } from '@/layers/types';
import { DefaultPalette } from '@/palettes/defaults';

const env = (over: Partial<RenderEnv> = {}): RenderEnv => ({
  zoom: 1,
  pixelRatio: 1,
  deviceScale: 1,
  size: { w: 400, h: 300 },
  paperRect: { x: 0, y: 0, w: 400, h: 300 },
  camera: { x: 0, y: 0, zoom: 1 },
  grid: { size: 40, orientation: 'flat' },
  palette: DefaultPalette,
  ...over,
});

/** The fills, the neatline and the letters; every character is 6 px wide. */
function recorder() {
  // each fill of a path, with the rectangles in it
  const fills: { rects: number[][]; rule: unknown; fill: unknown }[] = [];
  let path: number[][] = [];
  const rules: number[][] = [];
  const texts: { text: string; x: number; y: number }[] = [];
  const held: Record<string, unknown> = {};
  const c = new Proxy(held, {
    get(t, k: string) {
      if (k in t) return t[k];
      return vi.fn((...args: unknown[]) => {
        if (k === 'measureText') return { width: 6 * (args[0] as string).length };
        if (k === 'beginPath') path = [];
        if (k === 'rect') path.push(args as number[]);
        if (k === 'fill') fills.push({ rects: path, rule: args[0], fill: t.fillStyle });
        if (k === 'strokeRect') rules.push(args as number[]);
        if (k === 'fillText') {
          const [text, x, y] = args as [string, number, number];
          texts.push({ text, x, y });
        }
      });
    },
    set(t, k: string, v) {
      t[k] = v;
      return true;
    },
  });
  return { ctx: c as unknown as CanvasRenderingContext2D, fills, rules, texts };
}

const label = (text: string, near: number, far = near) => ({ text, near, far });

const border = (over: Partial<HexBorder> = {}): HexBorder => ({
  key: 'grid-1',
  neat: 24,
  size: 12,
  inset: 0,
  face: 'condensed',
  ink: '#112233',
  paper: '#eeeedd',
  columns: [label('A', 10), label('B', 80), label('C', 140)],
  rows: [label('1', 60, 90), label('2', 130, 160), label('3', 285)],
  ...over,
});

const state = (over: Partial<HexgridState> = {}) =>
  ({ size: 40, orientation: 'flat', border: border(), ...over }) as HexgridState;

function draw(s: HexgridState, e = env()) {
  const r = recorder();
  HexgridAdapter.drawOverGrid?.(r.ctx, s, e);
  return r;
}

describe('the border', () => {
  it('covers the outer strip in the paper’s colour and rules the neatline', () => {
    const { fills, rules } = draw(state());
    expect(fills).toEqual([
      {
        rects: [
          [0, 0, 400, 300],
          [24, 24, 352, 252],
        ],
        rule: 'evenodd',
        fill: '#eeeedd',
      },
    ]);
    expect(rules).toEqual([[24, 24, 352, 252]]);
  });

  it('labels columns top and bottom and rows down both sides, leaving the corners', () => {
    const { texts } = draw(state());
    // A stands under the left strip and 3 under the bottom one
    expect(texts).toEqual([
      { text: 'B', x: 80, y: 12 },
      { text: 'C', x: 140, y: 12 },
      { text: 'B', x: 80, y: 288 },
      { text: 'C', x: 140, y: 288 },
      { text: '1', x: 12, y: 60 },
      { text: '2', x: 12, y: 130 },
      { text: '1', x: 388, y: 90 },
      { text: '2', x: 388, y: 160 },
    ]);
  });

  it('starts at the trim: the labels sit inside it, the paper runs to the edge', () => {
    const { texts, fills, rules } = draw(state({ border: border({ inset: 20, neat: 44 }) }));
    expect(fills[0]!.rects[1]).toEqual([44, 44, 312, 212]);
    expect(rules).toEqual([[44, 44, 312, 212]]);
    expect(texts.find((t) => t.text === 'B')).toEqual({ text: 'B', x: 80, y: 32 });
    expect(texts.find((t) => t.text === '1')).toEqual({ text: '1', x: 32, y: 60 });
  });

  it('sets every second or third label when they would run together', () => {
    const columns = Array.from({ length: 20 }, (_, i) => label(`${i + 10}`, 40 + 10 * i));
    const { texts } = draw(state({ border: border({ columns, rows: [] }) }));
    // 12 px wide and 4.2 apart at least, 10 px between columns
    expect(texts.filter((t) => t.y === 12).map((t) => t.text)).toEqual([
      '10',
      '12',
      '14',
      '16',
      '18',
      '20',
      '22',
      '24',
      '26',
      '28',
    ]);
    expect(labelStep([0, 40, 80], 12, 4)).toBe(1);
    expect(labelStep([0, 7, 14], 12, 4)).toBe(3);
    expect(labelStep([0], 12, 4)).toBe(1);
  });

  it('draws nothing without a border, and no letters on screen under 4 device px', () => {
    expect(draw(state({ border: undefined })).fills).toEqual([]);
    expect(draw(state(), env({ deviceScale: 0.3 })).texts).toEqual([]);
    expect(draw(state(), env({ deviceScale: 0.3 })).fills).toHaveLength(1);
    expect(draw(state(), env({ deviceScale: 0.3, exporting: true })).texts.length).toBe(8);
  });

  it('keys on what it says and what it is drawn in', () => {
    const key = (b?: HexBorder) => HexgridAdapter.getInvalidationKey(state({ border: b }));
    const base = key(border());
    expect(key(border())).toBe(base);
    expect(key(undefined)).not.toBe(base);
    for (const over of [{ key: 'grid-2' }, { face: 'serif' }, { ink: '#000' }, { paper: '#000' }]) {
      expect(key(border(over))).not.toBe(base);
    }
  });

  it('leaves out a name in a hex that it would cut or cover', () => {
    const names = {
      key: 'k',
      // the hex at the paper's middle, and one centred 20 px in from the left
      q: [0, -3],
      r: [0, 2],
      name: ['D2', 'A2'],
      anchor: 0.62,
      inset: 0,
      border: border(),
    };
    const set = (b?: HexBorder) => {
      const r = recorder();
      HexgridAdapter.drawMain?.(
        r.ctx,
        state({ names, border: b, alpha: 1, lineWidth: 1, lineStyle: 'solid', inkNoise: 0 }),
        env(),
      );
      return r.texts.map((t) => t.text).join('');
    };
    expect(set()).toBe('D2A2');
    expect(set(border())).toBe('D2');
  });

  it('keeps the title inside the neatline', () => {
    const ctx = { measureText: () => ({ width: 40 }), save() {}, restore() {} } as never;
    const title = {
      resolvedTitle: 'Beach',
      titleSize: 20,
      anchor: 'top-left',
      inset: 24,
      face: 'serif',
    } as never;
    expect(titleBox(ctx, title, { w: 400, h: 300 })).toMatchObject({ x: 24, y: 24 });
    const clear = { ...(title as object), clear: 32 } as never;
    expect(titleBox(ctx, clear, { w: 400, h: 300 })).toMatchObject({ x: 32, y: 32 });
  });
});
