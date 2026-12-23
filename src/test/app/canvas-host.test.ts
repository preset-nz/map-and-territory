// What the canvas host does with the pointer and the exporter, through the mounted component:
// the renderer and the texture loader are stand-ins, the mirror and camera are the real ones.
import { createMirror, type PomBackend, PomProvider, type Row, type View } from '@preset.nz/pom';
import { act, render } from '@testing-library/react';
import { createElement, StrictMode } from 'react';
import { vi } from 'vitest';
import { CanvasHost } from '@/app/canvas-host';
import { mapExporter } from '@/app/export/render';
import { selection } from '@/app/selection';
import { camera, FIT, toPaper } from '@/app/view/camera';
import { paperView, viewToFitted } from '@/render/geometry';
import schema from '../schema.json';

const services = vi.hoisted(
  () => [] as { render: ReturnType<typeof vi.fn>; destroy: ReturnType<typeof vi.fn> }[],
);
vi.mock('@/render/service', () => ({
  default: class {
    onFirstDraw = null;
    init = () => true;
    resize = vi.fn();
    render = vi.fn();
    texture = vi.fn();
    destroy = vi.fn();
    constructor() {
      services.push(this);
    }
  },
}));
vi.mock('@/app/scene/textures', () => ({
  tauriTextureLoader: () => ({
    want: () => undefined,
    ready: async () => undefined,
    retryMissing: () => false,
  }),
}));

const row = (id: string, path: string, type: string, extra: Partial<Row> = {}): Row => ({
  id,
  path,
  name: path.split('/').pop() ?? '',
  type,
  role: 'node',
  parent: null,
  ...extra,
});

const rows: Row[] = [
  row('c', '/campaign/campaign', 'campaign'),
  row('maps', '/maps', 'category', { role: 'category', orders: { maps: ['m'] } }),
  row('m', '/maps/map', 'map', { parent: 'maps', orders: { layers: ['p', 'g'] } }),
  row('p', '/maps/map/paper', 'paper', { parent: 'm', values: { color: [1, 1, 1, 1] } }),
  row('g', '/maps/map/hexgrid', 'hexgrid', {
    parent: 'm',
    values: { size: 24, color: [0, 0, 0, 1] },
  }),
];

const VIEW = { w: 800, h: 600 };
const PAPER = { w: 1200, h: 900 };

const backend: PomBackend = {
  connect: async () => null,
  view: async (): Promise<View> => ({
    seq: 0,
    generation: 0,
    schema: schema as View['schema'],
    rows,
    projection: { papers: { m: PAPER } },
  }),
  status: async () => ({
    title: 'Untitled',
    path: null,
    unsaved: false,
    undo: null,
    redo: null,
    gesture: false,
    generation: 0,
  }),
  commands: async () => [],
  run: async () => 'nothing',
  begin: async () => 1,
  end: async () => undefined,
  cancel: async () => undefined,
  onUpdate: async () => () => undefined,
  onStatus: async () => () => undefined,
};

beforeAll(() => {
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
    },
  );
});
beforeEach(() => {
  services.length = 0;
  camera.set(FIT);
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(VIEW.w);
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(VIEW.h);
  HTMLElement.prototype.setPointerCapture = vi.fn();
});

async function start(strict = false) {
  const mirror = createMirror(backend);
  const onPointer = vi.fn();
  const host = createElement(PomProvider, { mirror }, createElement(CanvasHost, { onPointer }));
  const view = render(strict ? createElement(StrictMode, null, host) : host);
  await act(async () => {
    await mirror.start();
  });
  const wrap = view.getByRole('img', { name: 'Map canvas' });
  const fire = (type: string, x: number, y: number, extra: MouseEventInit = {}) => {
    const e = new MouseEvent(type, {
      clientX: x,
      clientY: y,
      button: 0,
      bubbles: true,
      ...extra,
    });
    Object.defineProperty(e, 'pointerId', { value: 7 });
    wrap.dispatchEvent(e);
  };
  const wheel = (x: number, y: number, extra: WheelEventInit) => {
    const e = new WheelEvent('wheel', { clientX: x, clientY: y, cancelable: true, ...extra });
    // jsdom's WheelEvent drops the pointer's position
    Object.defineProperties(e, { clientX: { value: x }, clientY: { value: y } });
    wrap.dispatchEvent(e);
    return e;
  };
  const space = (type: 'keydown' | 'keyup') =>
    window.dispatchEvent(new KeyboardEvent(type, { code: 'Space' }));
  return { view, wrap, onPointer, fire, wheel, space };
}

const fitted = paperView(VIEW, PAPER);
const paperAt = (x: number, y: number) => toPaper(camera.get(), viewToFitted(fitted, x, y));

describe('the canvas host', () => {
  it('pans with Space held, and gives the tool nothing', async () => {
    const { wrap, onPointer, fire, wheel, space } = await start();
    wheel(400, 300, { deltaY: -100, ctrlKey: true });
    const before = camera.get();
    space('keydown');
    expect(wrap.style.cursor).toBe('grab');
    fire('pointerdown', 400, 300);
    fire('pointermove', 370, 280);
    expect(wrap.setPointerCapture).toHaveBeenCalledWith(7);
    // the paper follows the hand
    expect(camera.get().x).toBeCloseTo(before.x + 30 / fitted.fit / before.zoom);
    expect(camera.get().y).toBeCloseTo(before.y + 20 / fitted.fit / before.zoom);
    fire('pointerup', 370, 280);
    expect(onPointer).not.toHaveBeenCalled();
    space('keyup');
    expect(wrap.style.cursor).toBe('');
    fire('pointermove', 400, 300);
    expect(onPointer).toHaveBeenCalledTimes(1);
  });

  it('stops panning when Space is let go mid-drag', async () => {
    const { onPointer, fire, wheel, space } = await start();
    wheel(400, 300, { deltaY: -100, ctrlKey: true });
    space('keydown');
    fire('pointerdown', 400, 300);
    space('keyup');
    const before = camera.get();
    fire('pointermove', 370, 280);
    expect(camera.get()).toBe(before);
    expect(onPointer).toHaveBeenCalledWith(
      'move',
      expect.anything(),
      expect.anything(),
      expect.anything(),
    );
  });

  it('zooms about the pointer, and pans on a plain scroll', async () => {
    const { wheel } = await start();
    const under = paperAt(500, 250);
    expect(wheel(500, 250, { deltaY: -50, metaKey: true }).defaultPrevented).toBe(true);
    expect(camera.get().zoom).toBeCloseTo(Math.exp(0.5));
    expect(paperAt(500, 250).x).toBeCloseTo(under.x);
    expect(paperAt(500, 250).y).toBeCloseTo(under.y);
    const before = camera.get();
    wheel(500, 250, { deltaX: 12, deltaY: 6 });
    expect(camera.get().zoom).toBe(before.zoom);
    expect(camera.get().x).toBeCloseTo(before.x + 12 / fitted.fit / before.zoom);
    expect(camera.get().y).toBeCloseTo(before.y + 6 / fitted.fit / before.zoom);
  });

  it('keeps a tool drag that ends outside the canvas', async () => {
    const { wrap, onPointer, fire } = await start();
    fire('pointerdown', 400, 300);
    fire('pointermove', -50, -40);
    fire('pointerup', -50, -40);
    fire('lostpointercapture', -50, -40);
    expect(wrap.setPointerCapture).toHaveBeenCalledWith(7);
    expect(onPointer.mock.calls.map(([kind, hit]) => [kind, hit === null])).toEqual([
      ['down', false],
      ['move', true],
      ['up', true],
      ['cancel', true],
    ]);
  });

  it('registers the exporter while mounted', async () => {
    const { view } = await start();
    camera.set({ x: 10, y: 10, zoom: 2 });
    const current = mapExporter()?.current();
    expect(current?.mapId).toBe('m');
    expect(current?.frame.camera).toEqual(FIT);
    expect(current?.logical).toEqual(PAPER);
    view.unmount();
    expect(mapExporter()).toBeNull();
    expect(services[0].destroy).toHaveBeenCalledTimes(1);
  });

  it('sends one frame per change, and leaves one canvas under StrictMode', async () => {
    const { wrap, view } = await start(true);
    expect(wrap.querySelectorAll('canvas')).toHaveLength(1);
    expect(services).toHaveLength(2);
    const [first, second] = services;
    expect(first.destroy).toHaveBeenCalledTimes(1);
    expect(mapExporter()?.target).toBe(second);
    // the mirror arriving sends two: its rows, then `ready` (the delta encoder drops a repeat)
    expect(second.render).toHaveBeenCalledTimes(2);
    act(() => camera.set({ x: 10, y: 10, zoom: 2 }));
    expect(second.render).toHaveBeenCalledTimes(3);
    expect(first.render).not.toHaveBeenCalled();
    view.unmount();
    act(() => camera.set(FIT));
    expect(second.render).toHaveBeenCalledTimes(3);
  });
});

it('says a booklet’s blank page is left blank', async () => {
  const booklet: Row[] = rows
    .map((r) => (r.id === 'c' ? { ...r, values: { booklet: 'spine' } } : r))
    .concat([row('page', '/pages/page', 'page')]);
  const connect = backend.view;
  backend.view = async () => ({ ...(await connect()), rows: booklet });
  try {
    const { view } = await start();
    expect(view.queryByText('Intentionally left blank')).toBeNull();
    act(() => selection.selectPage('page'));
    expect(view.getByText('Intentionally left blank')).toBeTruthy();
  } finally {
    backend.view = connect;
    selection.clear();
  }
});
