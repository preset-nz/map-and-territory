// The scene panel re-renders only for what it shows (epic 33 story 8). Every row that renders
// asks `actionsFor` what it offers, so its calls count the rows rendered.
import {
  createChannel,
  createMirror,
  type PomBackend,
  PomProvider,
  type Row,
  type Update,
  useMirror,
  type View,
} from '@preset.nz/pom';
import { act, fireEvent, render } from '@testing-library/react';
import { createElement, useSyncExternalStore } from 'react';
import { vi } from 'vitest';
import { ChannelProvider } from '@/app/document';
import { ScenePanel } from '@/app/scene/scene-panel';
import { actionsFor } from '@/app/scene/tree';
import { selection } from '@/app/selection';
import schema from '../schema.json';

vi.mock('@/app/scene/tree', async (original) => {
  const tree = await original<typeof import('@/app/scene/tree')>();
  return { ...tree, actionsFor: vi.fn(tree.actionsFor) };
});

const row = (id: string, path: string, type: string, extra: Partial<Row> = {}): Row => ({
  id,
  path,
  name: path.split('/').pop() ?? '',
  type,
  role: 'node',
  parent: null,
  ...extra,
});

/** A booklet: a page showing Map 01, and Map 02 on no page. */
const doc = (): Row[] => [
  row('c', '/campaign/campaign', 'campaign', { values: { name: 'Westmarch', booklet: 'spine' } }),
  row('maps', '/maps', 'category', { role: 'category', orders: { maps: ['m', 'm2'] } }),
  row('pages', '/pages', 'category', { role: 'category', orders: { pages: ['pg'] } }),
  row('pg', '/pages/page', 'page', {
    parent: 'pages',
    values: { name: 'Cover' },
    refs: { map: { node: 'm' } },
  }),
  row('m', '/maps/map', 'map', {
    parent: 'maps',
    values: { name: 'Map 01', visible: true },
    orders: { layers: ['f', 'n', 'h'] },
  }),
  row('m2', '/maps/map-2', 'map', { parent: 'maps', values: { name: 'Map 02', visible: true } }),
  row('f', '/maps/map/freeform', 'freeform', {
    parent: 'm',
    values: { name: 'Freeform 01', visible: true },
  }),
  row('n', '/maps/map/hex-noise', 'hex-noise', {
    parent: 'm',
    values: { name: 'Noise 01', visible: true },
  }),
  row('h', '/maps/map/hatch', 'hatch', {
    parent: 'm',
    values: { name: 'Hatch 01', visible: true },
    refs: { source: { node: 'f' } },
  }),
];

/** The app re-renders on every edit, so the panel's parent does here too. */
function Parent() {
  const mirror = useMirror();
  useSyncExternalStore(mirror.subscribe, () => mirror.seq);
  return createElement(ScenePanel);
}

async function start() {
  const rows = new Map(doc().map((r) => [r.id, r]));
  let send: (u: Update) => void = () => undefined;
  const backend: PomBackend = {
    connect: async () => null,
    view: async (): Promise<View> => ({
      seq: 0,
      generation: 0,
      schema: schema as View['schema'],
      rows: [...rows.values()],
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
    onUpdate: async (f) => {
      send = f;
      return () => undefined;
    },
    onStatus: async () => () => undefined,
  };
  const mirror = createMirror(backend);
  const view = render(
    createElement(
      PomProvider,
      { mirror },
      createElement(
        ChannelProvider,
        { channel: createChannel(backend) },
        createElement(Parent, null),
      ),
    ),
  );
  await act(async () => {
    await mirror.start();
  });

  let seq = 0;
  /** A commit: the touched rows come as new objects, as they do off the wire. Returns how many rows the panel rendered. */
  const commit = (changed: Row[], removed: string[] = []) => {
    for (const r of changed) rows.set(r.id, r);
    vi.mocked(actionsFor).mockClear();
    act(() =>
      send({
        seq: ++seq,
        generation: 0,
        label: 'Edit',
        changes: [],
        rows: structuredClone(changed),
        removed,
      }),
    );
    return vi.mocked(actionsFor).mock.calls.length;
  };
  /** The row `id` with `over` merged into its values, and `extra` over the rest. */
  const edit = (id: string, over: Row['values'] = {}, extra: Partial<Row> = {}): Row => {
    const r = rows.get(id) as Row;
    return { ...r, values: { ...r.values, ...over }, ...extra };
  };
  const names = () => view.queryAllByRole('treeitem').map((el) => el.textContent);
  return { view, commit, edit, names };
}

describe('what re-renders the scene panel', () => {
  beforeEach(() => selection.clear());

  it('not an edit that changes nothing it shows', async () => {
    const { commit, edit } = await start();
    // a freeform chunk painted: a new node, and its layer's row sent again
    const chunk = row('k', '/maps/map/freeform/0_0', 'chunk', {
      parent: 'f',
      values: { data: 'a' },
    });
    expect(commit([chunk, edit('f')])).toBe(0);
    expect(commit([{ ...chunk, values: { data: 'b' } }])).toBe(0);
    // values the panel doesn't display, on each kind of row it lists
    for (const id of ['c', 'pg', 'm', 'm2', 'f', 'n', 'h']) {
      expect(commit([edit(id, { opacity: 0.5 })]), id).toBe(0);
    }
  });

  it('a rename, on a layer, a hatch source and a map on no page', async () => {
    const { view, commit, edit, names } = await start();
    expect(commit([edit('n', { name: 'Hills' })])).toBeGreaterThan(0);
    expect(names()).toContain('Hills');
    expect(commit([edit('f', { name: 'Coast' })])).toBeGreaterThan(0);
    expect(view.getAllByTitle('Hatches Coast').length).toBeGreaterThan(0);
    expect(commit([edit('m2', { name: 'Isle' })])).toBeGreaterThan(0);
    // the page's Map menu lists the free maps by name
    fireEvent.contextMenu(view.getByText('Cover'));
    fireEvent.click(view.getByRole('menuitem', { name: 'Map' }));
    expect(await view.findByRole('menuitem', { name: 'Isle' })).toBeInTheDocument();
  });

  it('a visibility change', async () => {
    const { view, commit, edit } = await start();
    expect(commit([edit('n', { visible: false })])).toBeGreaterThan(0);
    expect(view.getByRole('button', { name: 'Show Noise 01' })).toBeInTheDocument();
  });

  it('a reorder, an add and a delete', async () => {
    const { commit, edit, names } = await start();
    const layers = (ids: string[]) => edit('m', {}, { orders: { layers: ids } });
    expect(commit([layers(['n', 'f', 'h'])])).toBeGreaterThan(0);
    expect(names().indexOf('Freeform 01')).toBeLessThan(names().indexOf('Noise 01'));
    const added = row('n2', '/maps/map/hex-noise-2', 'hex-noise', {
      parent: 'm',
      values: { name: 'Noise 02', visible: true },
    });
    expect(commit([added, layers(['n', 'f', 'h', 'n2'])])).toBeGreaterThan(0);
    expect(names()).toContain('Noise 02');
    expect(commit([layers(['n', 'f', 'h'])], ['n2'])).toBeGreaterThan(0);
    expect(names()).not.toContain('Noise 02');
  });

  it('a hatch given another source, and a page given another map', async () => {
    const { view, commit, edit, names } = await start();
    expect(commit([edit('h', {}, { refs: { source: { node: 'n' } } })])).toBeGreaterThan(0);
    expect(view.getAllByTitle('Hatches Noise 01').length).toBeGreaterThan(0);
    expect(commit([edit('pg', {}, { refs: { map: { node: 'm2' } } })])).toBeGreaterThan(0);
    // Map 02 moves under the page, and Map 01 to the maps on no page
    expect(names().indexOf('Map 02')).toBeLessThan(names().indexOf('Map 01'));
  });
});
