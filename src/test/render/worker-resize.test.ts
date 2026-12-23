// Resizing the window must never present an empty bitmap: setting a canvas's width or height
// clears it, so the worker does it only in the task that draws the picture (triage row 4).
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import type { RenderMessage, SceneFrame } from '@/render/types';

const log: string[] = [];

function recordingCanvas() {
  let w = 300;
  let h = 150;
  const canvas = {
    get width() {
      return w;
    },
    set width(v: number) {
      w = v;
      log.push(`width ${v}`);
    },
    get height() {
      return h;
    },
    set height(v: number) {
      h = v;
      log.push(`height ${v}`);
    },
    getContext: () => ctx,
  };
  const ctx: unknown = new Proxy({ canvas } as Record<string | symbol, unknown>, {
    get: (target, key) =>
      key in target
        ? target[key]
        : () => {
            log.push(String(key));
          },
    set: (target, key, value) => {
      target[key] = value;
      return true;
    },
  });
  return canvas;
}

// every map has a grid; hidden, so these frames draw only the paper
const HIDDEN_GRID = {
  id: 'g',
  type: 'hexgrid',
  visible: false,
  state: { size: 20, orientation: 'pointy' },
};

const frame = (w: number, h: number): SceneFrame => ({
  size: { w, h },
  pixelRatio: 2,
  paper: { size: { w: 1200, h: 750 }, color: '#ffffff' },
  camera: { x: 0, y: 0, zoom: 1 },
  layers: [{ id: 'p', type: 'paper', visible: true, state: { color: '#ffffff' } }, HIDDEN_GRID],
  palette: { terrain: {}, grid: { line: '#000000' } },
});

const send = (msg: unknown) =>
  (self.onmessage as (e: MessageEvent) => void)({ data: msg } as MessageEvent<RenderMessage>);

describe('the worker on a resize', () => {
  const canvas = recordingCanvas();
  const posted: string[] = [];

  beforeAll(async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    vi.stubGlobal('postMessage', (m: RenderMessage) => posted.push(m.type));
    vi.stubGlobal('fetch', () => Promise.reject(new Error('no kernel in this test')));
    await import('@/render/worker');
    send({ type: 'init', canvas, pixelRatio: 2 });
    await vi.waitFor(() => expect(posted).toContain('inited'));
    vi.useFakeTimers();
    send({ type: 'render', frame: frame(400, 300) });
    vi.runAllTimers();
  });

  afterAll(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('does not touch the bitmap for the resize message alone', () => {
    log.length = 0;
    send({ type: 'resize', buffer: { w: 500, h: 320 } });
    vi.runAllTimers();
    expect(log).toEqual([]);
  });

  it('resizes the bitmap and draws the picture in one task', () => {
    log.length = 0;
    send({ type: 'resize', buffer: { w: 600, h: 340 } });
    send({ type: 'render', frame: frame(600, 340) });
    // neither message's own task changes the canvas
    expect(log).toEqual([]);
    vi.advanceTimersToNextTimer();
    expect(log).toContain('width 1200');
    expect(log).toContain('height 680');
    expect(log).toContain('fillRect');
    expect(log.indexOf('width 1200')).toBeLessThan(log.indexOf('fillRect'));
  });

  it('sizes the bitmap to the buffer, not to a smaller view', () => {
    log.length = 0;
    send({ type: 'resize', buffer: { w: 800, h: 500 } });
    send({ type: 'render', frame: frame(600, 340) });
    vi.runAllTimers();
    expect(log.filter((op) => /^(width|height) /.test(op))).toEqual(['width 1600', 'height 1000']);
  });

  it('keeps a bitmap that covers the view when the view shrinks, and clears all of it', () => {
    const clears: unknown[] = [];
    const ctx = canvas.getContext() as { clearRect: (...a: number[]) => void };
    ctx.clearRect = (...a) => clears.push(a);
    send({ type: 'resize', buffer: { w: 800, h: 500 } });
    log.length = 0;
    send({ type: 'render', frame: frame(450, 300) });
    vi.runAllTimers();
    expect(log.filter((op) => /^(width|height) /.test(op))).toEqual([]);
    expect(clears).toContainEqual([0, 0, 1600, 1000]);
  });
});
