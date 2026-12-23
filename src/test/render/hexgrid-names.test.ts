import { describe, expect, it, vi } from 'vitest';
import { HexgridAdapter, type HexgridState, type HexNames } from '@/layers/adapters/hexgrid';
import { MUTED_INK_ALPHA } from '@/layers/adapters/title';
import { misregistrationShift } from '@/layers/hex-lines';
import type { RenderEnv } from '@/layers/types';
import { DefaultPalette } from '@/palettes/defaults';

const env = (over: Partial<RenderEnv> = {}): RenderEnv => ({
  zoom: 1,
  pixelRatio: 1,
  deviceScale: 1,
  size: { w: 200, h: 160 },
  paperRect: { x: 0, y: 0, w: 200, h: 160 },
  camera: { x: 0, y: 0, zoom: 1 },
  grid: { size: 20, orientation: 'pointy' },
  palette: DefaultPalette,
  ...over,
});

/** Every call and property write, in order. */
function recorder() {
  const log: string[] = [];
  const texts: { text: string; x: number; y: number; alpha: number; fill: string; font: string }[] =
    [];
  const held: Record<string, unknown> = { globalAlpha: 1 };
  const stack: Record<string, unknown>[] = [];
  const c = new Proxy(held, {
    get(t, k: string) {
      if (k in t) return t[k];
      if (k === 'canvas' || k === 'getTransform') return undefined;
      return vi.fn((...args: unknown[]) => {
        // every character 3 px wide
        if (k === 'measureText') return { width: 3 * (args[0] as string).length };
        log.push(`${k}(${JSON.stringify(args)})`);
        if (k === 'save') stack.push({ ...t });
        if (k === 'restore') Object.assign(t, stack.pop());
        if (k === 'fillText') {
          const [text, x, y] = args as [string, number, number];
          texts.push({
            text,
            x,
            y,
            alpha: t.globalAlpha as number,
            fill: t.fillStyle as string,
            font: t.font as string,
          });
        }
      });
    },
    set(t, k: string, v) {
      log.push(`${k}=${String(v)}`);
      t[k] = v;
      return true;
    },
  });
  return { ctx: c as unknown as CanvasRenderingContext2D, log, texts };
}

const names: HexNames = {
  key: 'grid-1',
  q: [0, 1, -1],
  r: [0, 0, 1],
  name: ['C4', 'D4', 'B5'],
  anchor: 0.62,
  inset: 0,
};

const state = (over: Partial<HexgridState> = {}): HexgridState => ({
  size: 20,
  orientation: 'pointy',
  color: '#000000',
  usePaletteColor: false,
  alpha: 1,
  lineWidth: 1,
  hairline: false,
  lineStyle: 'solid',
  dashLength: 4,
  gapLength: 2,
  seed: 'grid',
  misregistration: 0,
  cornerJitter: 0,
  widthNoise: 0,
  noiseScale: 24,
  joinCorners: true,
  inkNoise: 0,
  inkScale: 40,
  ...over,
});

const named = (over: Partial<HexgridState> = {}) =>
  state({ names, face: 'condensed', ink: '#112233', ...over });

/** The names drawn, each put back together from its two pieces, `x` at its middle. */
function draw(s: HexgridState, e = env()) {
  const r = recorder();
  HexgridAdapter.drawMain?.(r.ctx, s, e);
  const whole = [];
  for (let i = 0; i < r.texts.length; i += 2) {
    const [a, b] = [r.texts[i]!, r.texts[i + 1]!];
    const text = a.text + b.text;
    whole.push({ ...a, text, x: a.x + 1.5 * text.length });
  }
  return { log: r.log, texts: whole, pieces: r.texts };
}

describe('the names in the hexes', () => {
  it('sets one per named hex, above its centre, in the face and the muted ink', () => {
    const { texts } = draw(named());
    expect(texts.map((t) => t.text)).toEqual(['C4', 'D4', 'B5']);
    // hex (0, 0) is the paper's middle
    expect(texts[0]).toMatchObject({ x: 100, fill: '#112233', alpha: MUTED_INK_ALPHA });
    expect(texts[0]!.y).toBeCloseTo(80 - 0.62 * 20);
    expect(texts[0]!.font).toContain('6px "MT Barlow Condensed"');
    expect(texts[1]!.x).toBeCloseTo(100 + 20 * Math.sqrt(3));
  });

  it('keeps them as strong when the lines fade', () => {
    expect(draw(named({ alpha: 0.2 })).texts[0]!.alpha).toBe(MUTED_INK_ALPHA);
  });

  it('draws the lines exactly as before without names', () => {
    const before = draw(state()).log;
    expect(draw(state()).texts).toEqual([]);
    const after = draw(named()).log;
    expect(after.slice(0, before.length)).toEqual(before);
    expect(after.length).toBeGreaterThan(before.length);
  });

  it('shifts them with misregistration and not with corner jitter', () => {
    const flush = draw(named()).texts[0]!;
    const off = draw(named({ misregistration: 6, cornerJitter: 4 })).texts[0]!;
    const shift = misregistrationShift('grid', 6);
    expect(off.x - flush.x).toBeCloseTo(shift.x);
    expect(off.y - flush.y).toBeCloseTo(shift.y);
  });

  it('leaves out a name the paper’s edge would cut', () => {
    // hex q = -3 is centred 3.9 px left of the paper, -2 well inside, and r = -3 above the top
    const edge = { ...names, q: [-3, -2, 1], r: [0, 0, -3], name: ['A4', 'B4', 'C9'] };
    expect(draw(named({ names: edge })).texts.map((t) => t.text)).toEqual(['B4']);
  });

  it('leaves out a name the trim would cut', () => {
    // as above; with the trim 30 px in, B4 (centred at x 30) and D4 both lose out, C4 stays
    const edge = { ...names, inset: 30, q: [-2, 0], r: [0, 0], name: ['B4', 'C4'] };
    expect(draw(named({ names: edge })).texts.map((t) => t.text)).toEqual(['C4']);
  });

  it('sets a name as two pieces that repeat across the map', () => {
    const many = { ...names, name: ['C4', 'AB12', '0304'] };
    expect(draw(named({ names: many })).pieces.map((t) => t.text)).toEqual([
      'C',
      '4',
      'AB',
      '12',
      '03',
      '04',
    ]);
  });

  it('leaves out what the screen does not show', () => {
    const e = env({ visible: { x: 0, y: 0, w: 110, h: 160 } });
    expect(draw(named(), e).texts.map((t) => t.text)).toEqual(['C4', 'B5']);
    expect(draw(named(), { ...e, exporting: true }).texts).toHaveLength(3);
  });

  it('sets none on screen under 4 device px, and all of them in an export', () => {
    // 0.3 × 20 px = 6 paper px: 3.6 device px at 0.6
    expect(draw(named(), env({ deviceScale: 0.6 })).texts).toEqual([]);
    expect(draw(named(), env({ deviceScale: 0.7 })).texts).toHaveLength(3);
    expect(draw(named(), env({ deviceScale: 0.6, exporting: true })).texts).toHaveLength(3);
  });

  const floor = {
    key: 'floor-1',
    path: [{ closed: true, points: [50, 40, 150, 40, 150, 120, 50, 120] }],
    q: [0, 1],
    r: [0, 0],
    dx: [0, -2],
    dy: [0, 5],
  };

  it('keeps the lines and the names to a terrain edge’s floor', () => {
    const { log, texts } = draw(named({ floor }));
    expect(texts.map((t) => t.text)).toEqual(['C4', 'D4']);
    // D4 moved off the wall
    const usual = draw(named()).texts[1]!;
    expect(texts[1]!.x).toBeCloseTo(usual.x - 2);
    expect(texts[1]!.y).toBeCloseTo(usual.y + 5);
    const clip = log.findIndex((l) => l.startsWith('clip(["nonzero"]'));
    expect(clip).toBeGreaterThan(-1);
    expect(log.findIndex((l) => l.startsWith('stroke('))).toBeGreaterThan(clip);
    expect(draw(named()).log.some((l) => l.startsWith('clip('))).toBe(false);
    const key = (s: HexgridState) => HexgridAdapter.getInvalidationKey(s);
    expect(key(named({ floor }))).not.toBe(key(named()));
    expect(key(named({ floor: { ...floor, key: 'floor-2' } }))).not.toBe(key(named({ floor })));
  });

  it('leaves out a name an icon stands on, once the icon is there', () => {
    // a tall icon in hex (0, 0), as the stairs are: 24 px high, 12 wide
    const icons = { key: 'i', placed: [{ icon: 'stairs.svg', hexes: [{ q: 0, r: 0 }], unit: 20 }] };
    const mask = { width: 256, height: 512 } as ImageBitmap;
    const e = env({ icons: new Map([['stairs.svg', mask]]) });
    const s = named({ names: { ...names, anchor: 0.3 }, icons });
    expect(draw(s, e).texts.map((t) => t.text)).toEqual(['D4', 'B5']);
    expect(draw(s).texts).toHaveLength(3);
    const key = (g: HexgridState) => HexgridAdapter.getInvalidationKey(g);
    expect(key(s)).not.toBe(key({ ...s, icons: undefined }));
    expect(key(s)).not.toBe(key({ ...s, icons: { ...icons, key: 'j' } }));
  });

  it('keys on the names, the face and the ink', () => {
    const key = (s: HexgridState) => HexgridAdapter.getInvalidationKey(s);
    const base = key(named());
    expect(key(named({ names: { ...names } }))).toBe(base);
    expect(key(named({ names: { ...names, key: 'grid-2' } }))).not.toBe(base);
    expect(key(named({ face: 'serif' }))).not.toBe(base);
    expect(key(named({ ink: '#445566' }))).not.toBe(base);
    expect(base).not.toBe(key(state()));
    // nothing about names in the key of a grid that prints none
    expect(key(state()).endsWith(':0:40')).toBe(true);
  });
});
