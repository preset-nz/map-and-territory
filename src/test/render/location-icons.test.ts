// A place's icon on the map (epic 39 story 2), at the adapter.
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { insidesOf } from '@/layers/adapters/location-icon';
import { HIDDEN_ALPHA, LocationsAdapter, type LocationsState } from '@/layers/adapters/locations';
import type { RenderEnv } from '@/layers/types';

interface Draw {
  source: unknown;
  w: number;
  h: number;
  x: number;
  y: number;
  alpha: number;
}

/** Records what the map's canvas is asked to draw. */
function mapContext() {
  const log = {
    images: [] as Draw[],
    rects: [] as { x: number; y: number; w: number; h: number; dash: number[] }[],
    arcs: [] as number[],
    moves: [] as number[],
    texts: [] as { text: string; x: number; y: number }[],
  };
  let dash: number[] = [];
  let rect: { x: number; y: number; w: number; h: number } | null = null;
  const stack: number[] = [];
  const ctx = {
    globalAlpha: 1,
    save() {
      stack.push(this.globalAlpha);
    },
    restore() {
      this.globalAlpha = stack.pop() ?? 1;
    },
    beginPath() {
      rect = null;
    },
    rect(x: number, y: number, w: number, h: number) {
      rect = { x, y, w, h };
    },
    arc(_x: number, _y: number, r: number) {
      log.arcs.push(r);
    },
    fill() {},
    stroke() {
      if (rect) log.rects.push({ ...rect, dash });
    },
    moveTo(x: number) {
      log.moves.push(x);
    },
    lineTo() {},
    closePath() {},
    setLineDash(d: number[]) {
      dash = d;
    },
    fillText(text: string, x: number, y: number) {
      log.texts.push({ text, x, y });
    },
    strokeText() {},
    measureText: (t: string) => ({ width: t.length * 5 }),
    drawImage(
      source: unknown,
      _sx: number,
      _sy: number,
      _sw: number,
      _sh: number,
      x: number,
      y: number,
      w: number,
      h: number,
    ) {
      log.images.push({ source, x, y, w, h, alpha: this.globalAlpha });
    },
  };
  return { ctx: ctx as unknown as CanvasRenderingContext2D, log };
}

/** The scratch canvases the tint and the halving are made on. */
class Scratch {
  static made: Scratch[] = [];
  fills: { style: string; operation: string }[] = [];
  constructor(
    public width: number,
    public height: number,
  ) {
    Scratch.made.push(this);
  }
  getContext() {
    const fills = this.fills;
    return {
      fillStyle: '',
      globalCompositeOperation: 'source-over',
      drawImage() {},
      fillRect() {
        fills.push({ style: this.fillStyle, operation: this.globalCompositeOperation });
      },
    };
  }
}

beforeAll(() => vi.stubGlobal('OffscreenCanvas', Scratch));
afterAll(() => vi.unstubAllGlobals());

const mask = (width = 256, height = 512) => ({ width, height }) as ImageBitmap;

const env = (icons: [string, ImageBitmap | null][], deviceScale = 1) =>
  ({
    size: { w: 800, h: 600 },
    grid: { size: 40, orientation: 'pointy' },
    deviceScale,
    icons: new Map(icons),
  }) as unknown as RenderEnv;

const place = (extra: Partial<LocationsState['locations'][number]> = {}) => ({
  id: 'a',
  name: 'Lamp Rock',
  hexes: [{ q: 0, r: 0 }],
  number: 1,
  marker: 'number' as const,
  hidden: false,
  size: 1,
  icon: 'icons/light.svg',
  ...extra,
});

const state = (...locations: LocationsState['locations']): LocationsState => ({
  showLabels: true,
  labelStyle: 'plain',
  size: 1,
  face: 'serif',
  ink: '#123456',
  paper: '#eeeeee',
  locations,
});

function draw(s: LocationsState, e: RenderEnv) {
  const { ctx, log } = mapContext();
  LocationsAdapter.drawOverGrid?.(ctx, s, e);
  return log;
}

describe('a location with an icon', () => {
  it('draws the icon on its hex in place of the number, the name beside it', () => {
    const log = draw(state(place()), env([['icons/light.svg', mask()]]));
    // 0.9 of the hex radius on the long side, the mask's shape kept
    expect(log.images).toHaveLength(1);
    expect(log.images[0]).toMatchObject({ x: 391, y: 282, w: 18, h: 36 });
    expect(log.arcs).toEqual([]);
    expect(log.texts).toEqual([{ text: 'Lamp Rock', x: 415, y: 300 }]);
  });

  it('is the marker whatever the layer’s Marker says, and grows with both sizes', () => {
    const big = { ...state(place({ marker: 'none', size: 2 })), size: 1.5 };
    const log = draw(big, env([['icons/light.svg', mask(512, 512)]]));
    expect(log.images[0]).toMatchObject({ w: 108, h: 108 });
    expect(log.texts[0]?.x).toBeGreaterThan(454);
  });

  it('fills the mask’s alpha with the ink on a canvas of its own, once', () => {
    Scratch.made = [];
    const icons = env([['icons/light.svg', mask()]]);
    draw(state(place()), icons);
    const made = Scratch.made.length;
    expect(Scratch.made[0]?.fills).toEqual([{ style: '#123456', operation: 'source-in' }]);
    // drawn from a halved step no smaller than the 36 px it lands on: 512 → 256 → 128 → 64
    expect(Scratch.made.map((c) => c.height)).toEqual([512, 256, 128, 64]);
    // pan and zoom out again: nothing is tinted or halved anew
    draw(state(place()), icons);
    expect(Scratch.made).toHaveLength(made);
    // another ink is another tint
    draw({ ...state(place()), ink: '#000000' }, icons);
    expect(Scratch.made.length).toBeGreaterThan(made);
  });

  it('draws from the whole mask when it lands bigger than half of it', () => {
    Scratch.made = [];
    const log = draw(state(place()), env([['icons/light.svg', mask()]], 10));
    expect(Scratch.made).toHaveLength(1);
    expect(log.images[0]?.source).toBe(Scratch.made[0]);
  });

  it('draws a dashed box over the file’s name when the file is missing', () => {
    const log = draw(state(place()), env([['icons/light.svg', null]]));
    expect(log.images).toEqual([]);
    expect(log.rects).toEqual([{ x: 382, y: 282, w: 36, h: 36, dash: [4.8, 3.2] }]);
    expect(log.texts.map((t) => t.text)).toEqual(['light.svg', 'Lamp Rock']);
    expect(log.texts[0]?.x).toBe(400);
    expect(log.texts[0]?.y).toBeGreaterThan(318);
  });

  it('draws no marker while the file loads, and keeps the name', () => {
    const log = draw(state(place()), env([]));
    expect([log.images.length, log.rects.length, log.arcs.length]).toEqual([0, 0, 0]);
    expect(log.texts.map((t) => t.text)).toEqual(['Lamp Rock']);
  });

  it('draws a hidden place faint with a dashed ring round the icon', () => {
    const log = draw(state(place({ hidden: true })), env([['icons/light.svg', mask(512, 512)]]));
    expect(log.images[0]?.alpha).toBeCloseTo(HIDDEN_ALPHA);
    // clear of the icon's corners
    expect(log.arcs[0]).toBeGreaterThan(Math.hypot(18, 18));
    // the path starts with a move: WKWebView draws a lone arc solid
    expect(log.moves).toEqual([400 + (log.arcs[0] ?? 0)]);
  });

  it.each(['number', 'dot'] as const)(
    'starts a hidden %s’s ring with a move, so it is dashed',
    (marker) => {
      const log = draw(state(place({ hidden: true, marker, icon: undefined })), env([]));
      expect(log.moves).toEqual([400 + (log.arcs.at(-1) ?? 0)]);
    },
  );

  it('centres on the middle of an area, the name under it', () => {
    const log = draw(
      state(
        place({
          hexes: [
            { q: 0, r: 0 },
            { q: 1, r: 0 },
          ],
        }),
      ),
      env([['icons/light.svg', mask()]]),
    );
    const x = 400 + (Math.sqrt(3) * 40) / 2;
    expect((log.images[0]?.x ?? 0) + 9).toBeCloseTo(x);
    expect(log.texts[0]?.x).toBeCloseTo(x);
    expect(log.texts[0]?.y).toBeGreaterThan(318);
  });

  it('fills the drawing’s insides with paper under the ink, only in an unlisted layer', () => {
    const icons = env([
      ['icons/light.svg', mask()],
      [insidesOf('icons/light.svg'), mask()],
    ]);
    expect(draw(state(place()), icons).images).toHaveLength(1);
    expect(draw({ ...state(place()), listed: true }, icons).images).toHaveLength(1);
    Scratch.made = [];
    const unlisted = draw(
      { ...state(place()), listed: false, ink: '#010101', paper: '#fefefe' },
      icons,
    );
    expect(unlisted.images).toHaveLength(2);
    expect(unlisted.images[0]).toMatchObject({ x: 391, y: 282, w: 18, h: 36 });
    expect(Scratch.made.flatMap((c) => c.fills.map((f) => f.style))).toEqual([
      '#fefefe',
      '#010101',
    ]);
  });

  it('changes the layer’s key with its listing', () => {
    const key = (listed: boolean) =>
      LocationsAdapter.getInvalidationKey({ ...state(place()), listed });
    expect(key(true)).not.toBe(key(false));
  });

  it('changes the layer’s key with its path', () => {
    const key = (icon?: string) => LocationsAdapter.getInvalidationKey(state(place({ icon })));
    expect(key('a.svg')).not.toBe(key('b.svg'));
    expect(key('a.svg')).not.toBe(key(undefined));
  });
});
