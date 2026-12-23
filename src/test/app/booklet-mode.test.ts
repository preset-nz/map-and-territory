// Booklet mode (epic 32 story 5): the View menu's two ticks, which page is shown, the page
// drawn where Rust puts it, and switching modes leaving the document and Undo alone.
import {
  type Channel,
  createMirror,
  type PomBackend,
  PomProvider,
  type Row,
  type View,
} from '@preset.nz/pom';
import { act, render, renderHook } from '@testing-library/react';
import { createElement, type ReactNode } from 'react';
import { vi } from 'vitest';
import { BookletView } from '@/app/booklet/booklet-view';
import type { PagePreview } from '@/app/booklet/native';
import { PageSvg } from '@/app/booklet/page-svg';
import { shownPage } from '@/app/booklet/shown';
import { ChannelProvider } from '@/app/document';
import { setMapExporter } from '@/app/export/render';
import { selection } from '@/app/selection';
import { useToolBindings } from '@/app/tools/bindings';
import {
  MODE_BOOKLET,
  MODE_MAP,
  modeBindings,
  useModeBindings,
  useViewMode,
  viewMode,
} from '@/app/view/mode';
import schema from '../schema.json';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

const row = (id: string, path: string, type: string, extra: Partial<Row> = {}): Row => ({
  id,
  path,
  name: path.split('/').pop() ?? '',
  type,
  role: 'node',
  parent: null,
  ...extra,
});

/** A booklet of a cover (blank), a page with `m` on it and a back; `free` is on no page. */
const rows = (booklet = 'spine'): Row[] => [
  row('c', '/campaign/campaign', 'campaign', { values: { booklet } }),
  row('maps', '/maps', 'category', { role: 'category', orders: { maps: ['m', 'free'] } }),
  row('m', '/maps/map', 'map', { parent: 'maps', orders: { layers: ['p'] } }),
  row('free', '/maps/free', 'map', { parent: 'maps', values: { name: 'Fen' } }),
  row('p', '/maps/map/paper', 'paper', { parent: 'm' }),
  row('pages', '/pages', 'category', {
    role: 'category',
    orders: { pages: ['cover', 'inner', 'back'] },
  }),
  row('cover', '/pages/cover', 'page', { parent: 'pages' }),
  row('inner', '/pages/page', 'page', { parent: 'pages', refs: { map: { node: 'm' } } }),
  row('back', '/pages/back', 'page', { parent: 'pages' }),
];

const source = (all: Row[]) => ({
  node: (id: string) => all.find((r) => r.id === id),
  nodeAt: (path: string) => all.find((r) => r.path === path),
});

const sheet = (over: Partial<PagePreview> = {}): PagePreview => ({
  name: 'Page',
  number: 2,
  of: 4,
  page: [420, 595],
  map: '/maps/map',
  mapRect: { x: 28, y: 28, w: 364, h: 227.5 },
  mapPx: [1517, 948],
  dpi: 300,
  rule: 0.85,
  inks: { ground: [1, 1, 1], ink: [0, 0, 0], grey: [0.4, 0.4, 0.4] },
  lines: [
    { x: 28, y: 285.5, size: 16, bold: true, grey: false, text: 'Key to Fen' },
    { x: 51.4, y: 316.25, size: 9.5, bold: false, grey: true, text: 'Landmark' },
  ],
  icons: [],
  masks: [],
  leftOut: 0,
  ...over,
});

describe('the View menu’s modes', () => {
  it('ticks one, and greys Booklet in a collection', () => {
    const collection = modeBindings('map', false, () => undefined);
    expect(collection[MODE_MAP].pressed).toBe(true);
    expect(collection[MODE_BOOKLET]).toMatchObject({ pressed: false, enabled: false });
    const booklet = modeBindings('booklet', true, () => undefined);
    expect(booklet[MODE_MAP].pressed).toBe(false);
    expect(booklet[MODE_BOOKLET]).toMatchObject({ pressed: true, enabled: true });
  });

  it('shows Map in a collection and in another document', () => {
    viewMode.set('booklet', 3);
    expect(viewMode.get(true, 3)).toBe('booklet');
    expect(viewMode.get(false, 3)).toBe('map');
    expect(viewMode.get(true, 4)).toBe('map');
    viewMode.set('map', 0);
  });
});

describe('the page Booklet mode shows', () => {
  const all = source(rows());

  it('is the selected page, blank or not', () => {
    expect(shownPage({ kind: 'page', id: 'inner' }, all, null)).toEqual({
      kind: 'page',
      id: 'inner',
      map: 'm',
    });
    expect(shownPage({ kind: 'page', id: 'back' }, all, null)).toMatchObject({
      id: 'back',
      map: null,
    });
  });

  it('is the page of the selected map or of its layer', () => {
    expect(shownPage({ kind: 'map', id: 'm' }, all, 'back')).toMatchObject({ id: 'inner' });
    expect(shownPage({ kind: 'layer', id: 'p' }, all, 'back')).toMatchObject({ id: 'inner' });
  });

  it('is none for a map on no page', () => {
    expect(shownPage({ kind: 'map', id: 'free' }, all, 'back')).toEqual({
      kind: 'unplaced',
      map: 'free',
    });
  });

  it('stays where it was with no page or map selected, else is the cover', () => {
    expect(shownPage({ kind: 'campaign' }, all, 'back')).toMatchObject({ id: 'back' });
    expect(shownPage({ kind: 'none' }, all, null)).toMatchObject({ id: 'cover' });
    expect(shownPage({ kind: 'map', id: 'gone' }, all, 'gone')).toMatchObject({ id: 'cover' });
    expect(shownPage({ kind: 'none' }, source([]), null)).toEqual({ kind: 'none' });
  });
});

describe('the printed page', () => {
  const draw = (over: Partial<PagePreview> = {}, map: string | null = 'blob:map') =>
    render(
      createElement(PageSvg, { sheet: sheet(over), map, masks: ['blob:mask'], scale: 2 }),
    ).container.querySelector('svg') as SVGSVGElement;

  it('is the paper at its size, its map and its key as text where Rust puts them', () => {
    const svg = draw();
    expect(svg.getAttribute('viewBox')).toBe('0 0 420 595');
    expect([svg.getAttribute('width'), svg.getAttribute('height')]).toEqual(['840', '1190']);
    const map = svg.querySelector('[data-part="map"]');
    expect(['x', 'y', 'width', 'height'].map((a) => map?.getAttribute(a))).toEqual([
      '28',
      '28',
      '364',
      '227.5',
    ]);
    const lines = [...svg.querySelectorAll('text')].map((t) => [
      t.textContent,
      t.getAttribute('x'),
      t.getAttribute('y'),
      t.getAttribute('font-size'),
      t.getAttribute('font-weight'),
      t.getAttribute('fill'),
    ]);
    expect(lines).toEqual([
      ['Key to Fen', '28', '285.5', '16', '700', 'rgb(0 0 0)'],
      ['Landmark', '51.4', '316.25', '9.5', '400', 'rgb(102 102 102)'],
    ]);
  });

  it('is its ground alone when blank', () => {
    const svg = draw({ map: null, lines: [], rule: 0 }, null);
    expect([...svg.children].map((c) => c.getAttribute('data-part'))).toEqual(['ground']);
    expect(svg.textContent).toBe('');
  });

  it('has no rule round a map that runs off it, and draws the key’s icons', () => {
    const svg = draw({ rule: 0, icons: [{ icon: 0, rect: { x: 30, y: 300, w: 8, h: 10 } }] });
    expect(svg.querySelector('[data-part="rule"]')).toBeNull();
    expect(svg.querySelector('mask image')?.getAttribute('href')).toBe('blob:mask');
    const icon = svg.querySelector('[data-part="icon"]');
    expect(icon?.getAttribute('mask')).toBe(`url(#${svg.querySelector('mask')?.id})`);
  });
});

describe('switching modes', () => {
  let commit: ((key: string) => Promise<void>) | null = null;
  const run = vi.fn(async () => 'nothing' as never);
  const begin = vi.fn(async () => 1);

  async function start() {
    let seq = 0;
    let onUpdate: Parameters<PomBackend['onUpdate']>[0] = () => undefined;
    const backend: PomBackend = {
      connect: async () => null,
      view: async (): Promise<View> => ({
        seq: 0,
        generation: 0,
        schema: schema as View['schema'],
        rows: rows(),
        projection: {},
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
      run,
      begin,
      end: async () => undefined,
      cancel: async () => undefined,
      onUpdate: async (f) => {
        onUpdate = f;
        return () => undefined;
      },
      onStatus: async () => () => undefined,
    };
    const mirror = createMirror(backend);
    commit = async (label) => {
      await act(async () => {
        onUpdate({
          seq: ++seq,
          generation: 0,
          label,
          changes: [],
          rows: [],
          removed: [],
        });
      });
    };
    const wrapper = ({ children }: { children: ReactNode }) =>
      createElement(
        PomProvider,
        { mirror },
        createElement(ChannelProvider, { channel: { run } as unknown as Channel }, children),
      );
    const hook = renderHook(
      () => ({ modes: useModeBindings(), mode: useViewMode(), tools: useToolBindings() }),
      { wrapper },
    );
    const view = render(createElement(PomProvider, { mirror }, createElement(BookletView)));
    await act(async () => {
      await mirror.start();
    });
    return { hook, view };
  }

  const asked = () =>
    invoke.mock.calls.filter(([c]) => c === 'booklet_page').map(([, a]) => a.page);

  beforeAll(() => {
    vi.stubGlobal(
      'ResizeObserver',
      class {
        observe() {}
        disconnect() {}
      },
    );
    URL.createObjectURL = vi.fn(() => 'blob:map');
    URL.revokeObjectURL = vi.fn();
  });
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(800);
    vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(700);
    invoke.mockReset();
    run.mockClear();
    begin.mockClear();
    invoke.mockImplementation(async (command: string, args: { page?: string }) =>
      command === 'booklet_page'
        ? args.page === '/pages/page'
          ? sheet()
          : sheet({ name: 'Cover', number: 1, map: null, lines: [], rule: 0 })
        : undefined,
    );
  });
  afterEach(() => {
    selection.clear();
    setMapExporter(null);
    viewMode.set('map', 0);
  });

  it('is view state: nothing runs on the document, and the tick follows', async () => {
    const { hook } = await start();
    const tick = () => [
      hook.result.current.modes[MODE_MAP].pressed,
      hook.result.current.modes[MODE_BOOKLET].pressed,
    ];
    expect(tick()).toEqual([true, false]);
    expect(hook.result.current.tools['tool.paint'].enabled).toBe(true);
    act(() => hook.result.current.modes[MODE_BOOKLET].run?.());
    expect(hook.result.current.mode).toBe('booklet');
    expect(tick()).toEqual([false, true]);
    expect(hook.result.current.tools['tool.paint'].enabled).toBe(false);
    act(() => hook.result.current.modes[MODE_MAP].run?.());
    expect(tick()).toEqual([true, false]);
    expect(run).not.toHaveBeenCalled();
    expect(begin).not.toHaveBeenCalled();
    const commands = new Set(invoke.mock.calls.map(([c]) => c));
    expect([...commands].filter((c) => c !== 'booklet_page')).toEqual(['app_kit_menu_state']);
  });

  it('ticks the mode again when the ticked one is chosen', async () => {
    const { hook } = await start();
    invoke.mockClear();
    await act(async () => hook.result.current.modes[MODE_MAP].run?.());
    expect(invoke).toHaveBeenCalledWith('app_kit_menu_state', {
      states: [
        { id: MODE_MAP, checked: true },
        { id: MODE_BOOKLET, checked: false },
      ],
      textFocus: false,
    });
  });

  it('asks for the shown page again after an edit, and not otherwise', async () => {
    const drawn = vi.fn(async () => new ArrayBuffer(1));
    setMapExporter({
      current: () => null,
      of: (mapId) => ({ mapId, frame: {} as never, logical: { w: 1200, h: 750 } }),
      prepare: async () => undefined,
      target: { exportPng: drawn },
    });
    const { view } = await start();
    expect(view.getByRole('img', { name: 'Cover, page 1 of 4' })).toBeTruthy();
    expect(drawn).not.toHaveBeenCalled();
    await act(async () => selection.selectPage('inner'));
    expect(view.getByRole('img', { name: 'Page, page 2 of 4' })).toBeTruthy();
    expect(view.getByText('Key to Fen')).toBeTruthy();
    expect(view.getByText('Page · 2 of 4 · left-hand')).toBeTruthy();
    expect(asked()).toEqual(['/pages/cover', '/pages/page']);
    // the map at its size on screen, never its 1517 px of print
    expect(drawn).toHaveBeenCalledTimes(1);
    const out = (drawn.mock.calls[0] as unknown[])[2] as { w: number };
    expect(out.w).toBeLessThan(700);
    await commit?.('Rename');
    expect(asked()).toEqual(['/pages/cover', '/pages/page', '/pages/page']);
    expect(drawn).toHaveBeenCalledTimes(2);
  });

  it('says a map on no page doesn’t print', async () => {
    const { view } = await start();
    await act(async () => selection.selectMap('free'));
    expect(view.getByText('“Fen” is on no page, so it doesn’t print.')).toBeTruthy();
    expect(view.queryByRole('img')).toBeNull();
  });
});
