// Views of a map (epic 37): what a view's frame draws, what its rows offer, and that nothing
// done on a view reaches its base's layers.
import {
  createChannel,
  createMirror,
  type PomBackend,
  PomProvider,
  type Row,
  type Update,
  type View,
} from '@preset.nz/pom';
import { act, fireEvent, render, within } from '@testing-library/react';
import { createElement } from 'react';
import { vi } from 'vitest';
import { ChannelProvider } from '@/app/document';
import { noiseTarget } from '@/app/inspector/palette-strip';
import { layerOptions, settingOptions } from '@/app/inspector/schema';
import { notice } from '@/app/notice';
import { sceneCommandState } from '@/app/scene/commands';
import { createFrameBuilder, mapPaletteName } from '@/app/scene/frame';
import { ScenePanel } from '@/app/scene/scene-panel';
import { activeMapId, ownLayer, selection } from '@/app/selection';
import { locationsTarget, reshapeTarget } from '@/app/tools/pointer-tools';
import schema from '../schema.json';

const row = (id: string, path: string, type: string, extra: Partial<Row> = {}): Row => ({
  id,
  path,
  name: path.split('/').pop() ?? '',
  type,
  role: 'node',
  parent: null,
  ...extra,
});

const layer = (id: string, map: string, type: string, values: Row['values'] = {}): Row =>
  row(id, `/maps/${map}/${id}`, type, { parent: map, values: { visible: true, ...values } });

/** "Stretch" and a view of it that hides `high`, with a layer of its own between `low` and it. */
const doc = (): Row[] => [
  row('c', '/campaign/campaign', 'campaign', {
    values: { name: 'Coast' },
    refs: { palette: { node: 't-campaign' } },
  }),
  row('t-campaign', '/themes/campaign', 'palette', { values: { name: 'Doom Forge' } }),
  row('t-base', '/themes/base', 'palette', { values: { name: 'Fen' } }),
  row('maps', '/maps', 'category', { role: 'category', orders: { maps: ['base', 'view'] } }),
  row('base', '/maps/base', 'map', {
    parent: 'maps',
    values: { name: 'Stretch', visible: true },
    orders: { layers: ['paper', 'low', 'high', 'places', 'grid'] },
    refs: { palette: { node: 't-base' } },
  }),
  layer('paper', 'base', 'paper', { color: [1, 1, 1, 1] }),
  layer('low', 'base', 'freeform', { name: 'Low' }),
  layer('high', 'base', 'freeform', { name: 'High' }),
  {
    ...layer('places', 'base', 'locations', { name: 'Places' }),
    orders: { locations: ['cave'] },
  },
  row('cave', '/maps/base/places/cave', 'location', {
    parent: 'places',
    values: { name: 'Cave' },
  }),
  layer('grid', 'base', 'hexgrid', { name: 'Hex Grid', size: 24 }),
  row('view', '/maps/view', 'map', {
    parent: 'maps',
    values: { name: 'Stretch, view', visible: true },
    orders: { layers: ['mine'] },
    refs: { base: { node: 'base' } },
  }),
  layer('mine', 'view', 'freeform', { name: 'Mine' }),
];

const LISTED = ['paper', 'low', 'mine', 'high', 'places', 'grid'];
const projection = {
  stacks: { view: LISTED.filter((id) => id !== 'high') },
  listed: { view: LISTED },
  papers: { base: { w: 1200, h: 900 }, view: { w: 1200, h: 900 } },
};

function source(rows = doc()) {
  const byId = new Map(rows.map((r) => [r.id, r]));
  const byPath = new Map(rows.map((r) => [r.path, r]));
  return {
    schema,
    projection,
    node: (id: string) => byId.get(id),
    nodeAt: (path: string) => byPath.get(path),
  };
}

const SIZE = { w: 800, h: 600 };

describe('a view’s frame', () => {
  it('draws the stack Rust derived: the base’s layers and its own, without the hidden one', () => {
    const frame = createFrameBuilder(schema).build(source(), 'view', SIZE, 1);
    expect([...new Set(frame?.layers.map((l) => l.id))]).toEqual([
      'paper',
      'low',
      'mine',
      'places',
      'grid',
    ]);
  });

  it('follows a paint on the base', () => {
    const builder = createFrameBuilder(schema);
    const before = builder.build(source(), 'view', SIZE, 1);
    const voxels = { palette: [{ terrainId: 'forest' }], cells: '1 0*255' };
    const painted = doc().map((r) => (r.id === 'low' ? { ...r, orders: { chunks: ['ch'] } } : r));
    const chunk = row('ch', '/maps/base/low/0_0', 'chunk', { parent: 'low', values: { voxels } });
    const after = builder.build(source([...painted, chunk]), 'view', SIZE, 1);
    const cells = (f: typeof after) =>
      Object.keys(
        (f?.layers.find((l) => l.id === 'low')?.state as { cells: object } | undefined)?.cells ??
          {},
      );
    expect(cells(before)).toEqual([]);
    expect(cells(after)).toEqual(['0,0']);
  });

  it('takes its setting from its own, then its base’s, then the campaign’s', () => {
    const own = (maps: string[]) =>
      doc().map((r) =>
        maps.includes(r.id) ? r : r.type === 'map' ? { ...r, refs: { base: r.refs?.base } } : r,
      );
    expect(mapPaletteName(source(own(['base'])), 'view')).toBe('Fen');
    expect(mapPaletteName(source(own([])), 'view')).toBe('Doom Forge');
    const set = doc().map((r) =>
      r.id === 'view' ? { ...r, refs: { ...r.refs, palette: { node: 't-campaign' } } } : r,
    );
    expect(mapPaletteName(source(set), 'view')).toBe('Doom Forge');
  });

  it('words a follow by whose setting it is', () => {
    expect(settingOptions([], true, 'Fen', [], 'Stretch')[0]?.label).toBe("Stretch's (Fen)");
  });
});

describe('a view with its own coast over the base’s painting', () => {
  const curve = (x: number) => ({ closed: true, points: [0, 0, 0, 0, x, 0, x, 0] });
  const region = (q: number[], fill: number, x?: number) => ({
    q,
    r: q.map(() => 0),
    fill: q.map(() => fill),
    path: x === undefined ? [] : [curve(x)],
  });
  const shape = (key: string, land: number, flats: number[]) => ({
    key,
    source: 'low',
    fills: [{ terrainId: 'sand' }, { terrainId: 'sea' }],
    sea: region([3], 1),
    flats: region(flats, 0, flats.length ? land + 1 : undefined),
    land: region([0], 0, land),
    line: [curve(land)],
    again: [],
    width: 2,
  });
  const rows = () => {
    const extra = [
      layer('bc', 'base', 'coast', {}),
      layer('bh', 'base', 'hatch', {}),
      layer('vc', 'view', 'coast', {}),
    ].map((r) => (r.type === 'paper' ? r : { ...r, refs: { source: { node: 'low' } } }));
    const stack = ['paper', 'low', 'bc', 'vc', 'bh', 'high', 'grid'];
    const all = doc().map((r) =>
      r.id === 'base'
        ? { ...r, orders: { layers: ['paper', 'low', 'bc', 'bh', 'high', 'places', 'grid'] } }
        : r.id === 'view'
          ? { ...r, orders: { layers: ['mine', 'vc'] } }
          : r,
    );
    return {
      ...source([...all, ...extra]),
      projection: {
        ...projection,
        stacks: { view: stack },
        coast: { bc: shape('low-water', 10, [1]) },
        viewCoast: { view: { vc: shape('high-tide', 20, []) } },
      },
    };
  };
  const states = (mapId: string) => {
    const frame = createFrameBuilder(schema).build(rows(), mapId, SIZE, 1);
    return (id: string) =>
      frame?.layers.find((l) => l.id === id)?.state as Record<string, never> | undefined;
  };

  it('draws the view’s coast and not the base’s, and no fill on the source', () => {
    const view = states('view');
    expect(view('vc')?.shape).toMatchObject({ key: 'high-tide' });
    expect(view('bc')?.shape).toBeUndefined();
    expect(view('low')?.coasted).toBe(true);
  });

  it('clips the base’s hatch to the edge each map draws: the flats are sea in the view', () => {
    const regions = (mapId: string) =>
      (states(mapId)('bh')?.coast as { regions: object[] } | undefined)?.regions.map((r) =>
        Object.keys(r),
      );
    expect(regions('view')).toEqual([['3,0'], [], ['0,0']]);
    expect(regions('base')).toEqual([['3,0'], ['1,0'], ['0,0']]);
  });

  it('leaves the base drawing its own', () => {
    expect(states('base')('bc')?.shape).toMatchObject({ key: 'low-water' });
  });

  it('lists the base’s layers as sources in the view, marked with its name', () => {
    expect(layerOptions(rows(), 'vc', 'coast', 'source').map((o) => o.label)).toContain(
      'Low (Stretch)',
    );
    expect(layerOptions(rows(), 'bc', 'coast', 'source').map((o) => o.label)).toEqual([
      'High',
      'Low',
    ]);
  });
});

describe('a base layer selected in a view', () => {
  const picked = (id: string) => ({ kind: 'layer', id, view: 'view' }) as const;

  it('keeps the view open, and is nobody’s to edit there', () => {
    expect(activeMapId(picked('low'), source())).toBe('view');
    expect(ownLayer(picked('low'), source())).toBeNull();
    expect(ownLayer(picked('cave'), source())).toBeNull();
    expect(ownLayer({ kind: 'layer', id: 'mine' }, source())).toBe('mine');
    // picked under its own map, it is that map's
    expect(ownLayer({ kind: 'layer', id: 'low' }, source())).toBe('low');
  });

  it('offers no delete or move, but a layer can go above it', () => {
    const state = sceneCommandState(picked('low'), source());
    expect(state.target).toBeNull();
    expect(state.canMove).toEqual({ forward: false, backward: false });
    expect(state.ownPath).toBeNull();
    expect(state.layerPath).toBe('/maps/base/low');
    expect(state.mapPath).toBe('/maps/view');
    expect(sceneCommandState(picked('cave'), source()).layerPath).toBeNull();
  });

  it('is no target for the location tools or the noise swatches', () => {
    expect(reshapeTarget(source(), picked('cave'))).toBeNull();
    // a new place makes the view its own layer
    expect(locationsTarget(source(), picked('places'), 'view')).toBeNull();
    const noise = doc().map((r) => (r.id === 'low' ? { ...r, type: 'hex-noise' } : r));
    expect(noiseTarget(picked('low'), source(noise), [])).toBeNull();
  });

  it('lets a view’s own layer move across base layers', () => {
    const state = sceneCommandState({ kind: 'layer', id: 'mine' }, source());
    expect(state.canMove).toEqual({ forward: true, backward: true });
  });
});

async function panel(refuse?: string) {
  const ran: [string, unknown][] = [];
  const rows = doc();
  const backend: PomBackend = {
    connect: async () => null,
    view: async (): Promise<View> => ({
      seq: 0,
      generation: 0,
      schema: schema as View['schema'],
      rows,
      projection,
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
    run: async (id, payload) => {
      ran.push([id, payload]);
      if (refuse) throw new Error(refuse);
      return 'nothing';
    },
    begin: async () => 1,
    end: async () => undefined,
    cancel: async () => undefined,
    onUpdate: async (_: (u: Update) => void) => () => undefined,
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
        createElement(ScenePanel),
      ),
    ),
  );
  await act(async () => {
    await mirror.start();
  });
  // the view's rows are the ones after its own map row
  const items = () => view.getAllByRole('treeitem');
  const inView = (name: string) => {
    const from = items().findIndex((el) => el.textContent === 'Stretch, view');
    return items()
      .slice(from)
      .find((el) => el.textContent === name) as HTMLElement;
  };
  const viewNames = () =>
    items()
      .slice(items().findIndex((el) => el.textContent === 'Stretch, view'))
      .map((el) => el.textContent);
  return { view, ran, inView, viewNames };
}

describe('a view in the scene panel', () => {
  beforeEach(() => selection.clear());

  it('lists the whole stack, top first, and marks itself a view', async () => {
    const { view, viewNames } = await panel();
    expect(viewNames()).toEqual([
      'Stretch, view',
      'Hex Grid',
      'Places',
      'Cave',
      'High',
      'Mine',
      'Low',
      'Paper',
    ]);
    expect(view.getByRole('img', { name: 'View of Stretch' })).toBeTruthy();
  });

  it('shows and hides a base layer on the view, and gives paper and grid no eye', async () => {
    const { ran, inView } = await panel();
    await act(async () => {
      fireEvent.click(within(inView('Low')).getByRole('button', { name: 'Hide Low' }));
    });
    await act(async () => {
      fireEvent.click(within(inView('High')).getByRole('button', { name: 'Show High' }));
    });
    expect(ran).toEqual([
      ['map.set-hidden', { at: '/maps/view', layer: 'low', hidden: true }],
      ['map.set-hidden', { at: '/maps/view', layer: 'high', hidden: false }],
    ]);
    expect(within(inView('Hex Grid')).queryByRole('button')).toBeNull();
    expect(within(inView('Paper')).queryByRole('button')).toBeNull();
  });

  it('never renames a base layer: a double click opens its map with it selected', async () => {
    const { view, inView } = await panel();
    fireEvent.click(inView('Low'));
    expect(selection.get()).toEqual({ kind: 'layer', id: 'low', view: 'view' });
    fireEvent.doubleClick(inView('Low'));
    expect(view.queryByRole('textbox')).toBeNull();
    expect(selection.get()).toEqual({ kind: 'layer', id: 'low' });
  });

  it('offers nothing in a base layer’s context menu', async () => {
    const { view, inView } = await panel();
    fireEvent.contextMenu(inView('Low'));
    for (const name of ['Rename', 'Duplicate', 'Delete']) {
      const item = await view.findByRole('menuitem', { name });
      expect(item.getAttribute('aria-disabled')).toBe('true');
    }
  });

  it('says why a map with views stays', async () => {
    const show = vi.spyOn(notice, 'show');
    const { view } = await panel(
      'command payload: Stretch has views: Stretch, view. Delete them first.',
    );
    fireEvent.contextMenu(view.getByText('Stretch'));
    await act(async () => {
      fireEvent.click(await view.findByRole('menuitem', { name: 'Delete' }));
    });
    expect(show).toHaveBeenCalledWith(
      'Stretch has views: Stretch, view. Delete them first.',
      'error',
      'Delete',
    );
  });
});
