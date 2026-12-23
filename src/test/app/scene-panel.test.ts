import {
  createChannel,
  createMirror,
  type PomBackend,
  PomProvider,
  type Row,
  type View,
} from '@preset.nz/pom';
import { act, fireEvent, render, within } from '@testing-library/react';
import { createElement } from 'react';
import { ChannelProvider } from '@/app/document';
import { sceneCommandState } from '@/app/scene/commands';
import { ScenePanel } from '@/app/scene/scene-panel';
import {
  actionsFor,
  displayName,
  furnitureTopFirst,
  hatchingRows,
  isBooklet,
  layersTopFirst,
  mapsOffPages,
  pageMap,
  type TreeRow,
} from '@/app/scene/tree';
import { activeMapId, selection } from '@/app/selection';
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

const doc = (): Row[] => [
  row('c', '/campaign/campaign', 'campaign', { values: { name: 'Westmarch' } }),
  row('maps', '/maps', 'category', { role: 'category', orders: { maps: ['m'] } }),
  row('m', '/maps/map', 'map', {
    parent: 'maps',
    values: { name: 'Map 01', visible: true },
    orders: { layers: ['p', 'f', 'n', 'g'] },
  }),
  row('p', '/maps/map/paper', 'paper', { parent: 'm', values: { color: [1, 1, 1, 1] } }),
  row('f', '/maps/map/freeform', 'freeform', {
    parent: 'm',
    values: { name: 'Freeform 01', visible: true },
  }),
  row('n', '/maps/map/hex-noise', 'hex-noise', {
    parent: 'm',
    values: { name: 'Hex Noise 01', visible: false },
  }),
  row('g', '/maps/map/hexgrid', 'hexgrid', {
    parent: 'm',
    values: { name: 'Hex Grid', visible: true },
  }),
];

/** The map as a spine booklet: a cover, the map's page, a blank page and the back, and a second map on no page (epic 32). */
const booklet = (): Row[] =>
  doc()
    .map((r) =>
      r.id === 'c'
        ? { ...r, values: { ...r.values, booklet: 'spine' } }
        : r.id === 'maps'
          ? { ...r, orders: { maps: ['m', 'm2'] } }
          : r,
    )
    .concat([
      row('m2', '/maps/map-2', 'map', { parent: 'maps', values: { name: 'Map 02' } }),
      row('pages', '/pages', 'category', {
        role: 'category',
        orders: { pages: ['cover', 'p1', 'p2', 'back'] },
      }),
      row('cover', '/pages/page', 'page', { parent: 'pages', values: { name: 'Cover' } }),
      row('p1', '/pages/page-2', 'page', {
        parent: 'pages',
        values: { name: 'Page 01' },
        refs: { map: { node: 'm' } },
      }),
      row('p2', '/pages/page-3', 'page', { parent: 'pages', values: { name: 'Page 02' } }),
      row('back', '/pages/page-4', 'page', { parent: 'pages', values: { name: 'Back' } }),
    ]);

/** The same map with two titles in its `furniture`, the newer last. */
const withTitles = (): Row[] =>
  doc()
    .map((r) =>
      r.id === 'm'
        ? { ...r, orders: { layers: ['p', 'f', 'n', 'g'], furniture: ['t1', 't2'] } }
        : r,
    )
    .concat([
      row('t1', '/maps/map/title', 'title', {
        parent: 'm',
        values: { name: 'Title 01', visible: true },
      }),
      row('t2', '/maps/map/title-2', 'title', {
        parent: 'm',
        values: { name: 'Title 02', visible: true },
      }),
    ]);

function source(rows: Row[]) {
  return {
    schema,
    node: (id: string) => rows.find((r) => r.id === id),
    nodeAt: (p: string) => rows.find((r) => r.path === p),
  };
}

describe('scene tree logic', () => {
  it('names rows by their name value, or their kind', () => {
    const rows = doc();
    expect(displayName(rows[0], schema)).toBe('Westmarch');
    expect(displayName(rows[3], schema)).toBe('Paper');
  });

  it('lists layers top first', () => {
    expect(layersTopFirst(doc()[2])).toEqual(['g', 'n', 'f', 'p']);
  });

  it('lists furniture top first, and none for a map without the order', () => {
    expect(furnitureTopFirst(withTitles().find((r) => r.id === 'm'))).toEqual(['t2', 't1']);
    expect(furnitureTopFirst(doc()[2])).toEqual([]);
  });

  it('names a title by its name and offers it what a layer has', () => {
    const t = withTitles().find((r) => r.id === 't1') as Row;
    expect(displayName(t, schema)).toBe('Title 01');
    expect(displayName({ ...t, values: {} }, schema)).toBe('Title');
    expect(actionsFor(t)).toEqual({ rename: true, visible: true, duplicate: true, delete: true });
  });

  it('offers only show and hide on the grid, and nothing on the paper', () => {
    const [, , map, paper, freeform, , grid] = doc();
    expect(actionsFor(paper)).toEqual({
      rename: false,
      visible: undefined,
      duplicate: false,
      delete: false,
    });
    // a place has an eye of its own, and still can't be duplicated
    const bed = { id: 'b', path: '/maps/map/locations/bed', type: 'location' };
    expect(actionsFor({ ...bed, values: { name: 'Bed', visible: false } })).toEqual({
      rename: true,
      visible: false,
      duplicate: false,
      delete: true,
    });
    expect(actionsFor(grid)).toMatchObject({ visible: true, duplicate: false, delete: false });
    expect(actionsFor(freeform)).toMatchObject({ rename: true, duplicate: true, delete: true });
    expect(actionsFor(map)).toMatchObject({ rename: true, duplicate: true, delete: true });
  });
});

describe('the Hatching section rows', () => {
  const r = (id: string, type: string, src?: string): TreeRow => ({
    id,
    path: `/${id}`,
    type,
    ...(src ? { refs: { source: { node: src } } } : {}),
  });
  const rows = new Map(
    [
      r('f', 'freeform'),
      r('n', 'hex-noise'),
      r('a', 'hatch', 'f'),
      r('b', 'hatch', 'n'),
      r('c', 'hatch', 'f'),
      r('d', 'hatch'),
      r('e', 'hatch', 'gone'),
    ].map((x) => [x.id, x]),
  );
  const node = (id: string) => rows.get(id);
  const brief = (x: ReturnType<typeof hatchingRows>) =>
    x.map(
      (y) =>
        `${y.role === 'child' ? '  ' : ''}${y.layer}${y.line ? `:${y.line}` : ''}${y.foldable ? '+' : ''}`,
    );

  it('by hatch: top first, each source under it, none for a disconnected or missing source', () => {
    expect(brief(hatchingRows(['f', 'n', 'a', 'b', 'c', 'd', 'e'], node))).toEqual([
      'a+',
      '  f:only',
      'b+',
      '  n:only',
      'c+',
      '  f:only',
      'd',
      'e',
    ]);
    const keys = hatchingRows(['a', 'c'], node).map((x) => x.key);
    expect(new Set(keys).size).toBe(keys.length);
  });

  it('by hatch: a folded hatch drops its source', () => {
    expect(brief(hatchingRows(['a', 'b'], node, 'hatch', new Set(['a'])))).toEqual([
      'a+',
      'b+',
      '  n:only',
    ]);
  });

  it('by source: each source once, its hatches under it with first, middle and last lines', () => {
    expect(brief(hatchingRows(['a', 'b', 'c', 'd', 'e'], node, 'source'))).toEqual([
      'f+',
      '  a:first',
      '  c:last',
      'n+',
      '  b:only',
      'd',
      'e',
    ]);
    expect(
      hatchingRows(['a', 'c', 'a'], node, 'source').filter((x) => x.line === 'middle'),
    ).toHaveLength(1);
    expect(brief(hatchingRows(['a', 'c'], node, 'source', new Set(['f'])))).toEqual(['f+']);
  });

  it('is empty when no layer is a hatch', () => {
    expect(hatchingRows(['f', 'n'], node)).toEqual([]);
    expect(hatchingRows(['f', 'n'], node, 'source')).toEqual([]);
  });
});

describe('a booklet in the scene (epic 32)', () => {
  const rows = booklet();
  const find = (id: string) => rows.find((r) => r.id === id);

  it('knows a booklet, a page’s map and the maps on no page', () => {
    expect(isBooklet(find('c'))).toBe(true);
    expect(isBooklet(doc()[0])).toBe(false);
    expect(pageMap(find('p1'))).toBe('m');
    expect(pageMap(find('cover'))).toBeNull();
    expect(
      mapsOffPages(
        ['m', 'm2'],
        rows.filter((r) => r.type === 'page'),
      ),
    ).toEqual(['m2']);
  });

  it('draws a page’s map, and Delete names it a Page', () => {
    expect(activeMapId({ kind: 'page', id: 'p1' }, source(rows))).toBe('m');
    // a blank page draws no map; in a collection the page doesn't count
    expect(activeMapId({ kind: 'page', id: 'cover' }, source(rows))).toBeNull();
    const collection = rows.map((r) => (r.id === 'c' ? { ...r, values: {} } : r));
    expect(activeMapId({ kind: 'page', id: 'cover' }, source(collection))).toBe('m');
    expect(sceneCommandState({ kind: 'page', id: 'p2' }, source(rows)).target?.title).toBe('Page');
    expect(actionsFor(find('p2') as Row)).toEqual({ rename: true, duplicate: false, delete: true });
  });
});

describe('scene command state', () => {
  const rows = source(doc());

  it('targets the selected layer and allows moves only between the anchors', () => {
    const top = sceneCommandState({ kind: 'layer', id: 'n' }, rows);
    expect(top.target).toEqual({ path: '/maps/map/hex-noise', title: 'Layer', anchor: false });
    expect(top.layerPath).toBe('/maps/map/hex-noise');
    expect(top.canMove).toEqual({ forward: false, backward: true });
    const bottom = sceneCommandState({ kind: 'layer', id: 'f' }, rows);
    expect(bottom.canMove).toEqual({ forward: true, backward: false });
  });

  it('never moves, duplicates or deletes an anchor', () => {
    const grid = sceneCommandState({ kind: 'layer', id: 'g' }, rows);
    expect(grid.target?.anchor).toBe(true);
    expect(grid.canMove).toEqual({ forward: false, backward: false });
  });

  it("adds a layer to the grid's map, just below the grid, when the grid is selected", () => {
    const grid = sceneCommandState({ kind: 'layer', id: 'g' }, rows);
    expect(grid.mapPath).toBe('/maps/map');
    expect(grid.layerPath).toBeNull();
  });

  it('never moves a title or adds a layer above it, and calls it a Title', () => {
    const s = sceneCommandState({ kind: 'layer', id: 't1' }, source(withTitles()));
    expect(s.target).toEqual({ path: '/maps/map/title', title: 'Title', anchor: false });
    expect(s.mapPath).toBe('/maps/map');
    expect(s.layerPath).toBeNull();
    expect(s.canMove).toEqual({ forward: false, backward: false });
  });

  it('adds layers to the active map, above nothing when a map is selected', () => {
    const s = sceneCommandState({ kind: 'map', id: 'm' }, rows);
    expect(s.mapPath).toBe('/maps/map');
    expect(s.layerPath).toBeNull();
    expect(s.target?.title).toBe('Map');
  });
});

describe('the scene panel', () => {
  function mount(rows: Row[] = doc()) {
    const ran: { id: string; payload: unknown }[] = [];
    const backend: PomBackend = {
      connect: async () => null,
      view: async (): Promise<View> => ({
        seq: 0,
        generation: 0,
        schema: schema as View['schema'],
        rows,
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
        ran.push({ id, payload });
        return 'nothing';
      },
      begin: async () => 1,
      end: async () => undefined,
      cancel: async () => undefined,
      onUpdate: async () => () => undefined,
      onStatus: async () => () => undefined,
    };
    const mirror = createMirror(backend);
    const channel = createChannel(backend);
    const view = render(
      createElement(
        PomProvider,
        { mirror },
        createElement(ChannelProvider, { channel }, createElement(ScenePanel)),
      ),
    );
    return { view, mirror, ran };
  }

  beforeEach(() => selection.clear());

  describe('dragging a map onto a page', () => {
    /** The pointer is over `target` from here on: jsdom lays nothing out. */
    const over = (target: Element | null) => {
      document.elementFromPoint = () => target;
    };
    const start2 = async () => {
      const r = await start(booklet());
      const item = (name: string) =>
        r.view.getAllByRole('treeitem').find((el) => el.textContent === name) as HTMLElement;
      const drag = (from: HTMLElement, to: Element | null, x = 40) => {
        over(to);
        fireEvent.pointerDown(from, { button: 0, clientX: 0, clientY: 0, pointerId: 1 });
        fireEvent.pointerMove(from, { clientX: x, clientY: 0, pointerId: 1 });
      };
      // the command reaches the backend a tick later
      const drop = async (from: HTMLElement) => {
        await act(async () => {
          fireEvent.pointerUp(from, { clientX: 40, clientY: 0, pointerId: 1 });
          fireEvent.click(from);
        });
      };
      return { ...r, item, drag, drop };
    };

    it('marks the page under the pointer, and places the map there', async () => {
      const { item, drag, drop, ran } = await start2();
      const map = item('Map 02');
      const block = item('Page 02').closest('[data-drop-page]') as HTMLElement;
      drag(map, item('Page 02'));
      expect(block.className).toContain('ring-1');
      await drop(map);
      expect(block.className).not.toContain('ring-1');
      expect(ran).toEqual([
        { id: 'page.set-map', payload: { at: '/pages/page-3', map: '/maps/map-2' } },
      ]);
      expect(selection.get()).toEqual({ kind: 'page', id: 'p2' });
    });

    it('drops onto a page by its map’s row too, and does nothing off the pages', async () => {
      const { item, drag, drop, ran } = await start2();
      const map = item('Map 02');
      drag(map, item('Westmarch'));
      await drop(map);
      expect(ran).toEqual([]);
      drag(map, item('Map 01'));
      await drop(map);
      expect(ran[0]?.payload).toEqual({ at: '/pages/page-2', map: '/maps/map-2' });
    });

    it('takes a press that barely moves as a click, and a cancelled drag as nothing', async () => {
      const { item, drag, drop, ran } = await start2();
      const map = item('Map 02');
      drag(map, item('Page 02'), 2);
      await drop(map);
      expect(ran).toEqual([]);
      expect(selection.get()).toEqual({ kind: 'map', id: 'm2' });
      drag(map, item('Page 02'));
      fireEvent.pointerCancel(map);
      fireEvent.pointerUp(map, { clientX: 40, clientY: 0, pointerId: 1 });
      expect(ran).toEqual([]);
    });
  });

  /** Ink and Hatch both hatch Freeform 01; Shading hatches Hex Noise 01; Loose is disconnected. */
  const hatchDoc = (): Row[] => {
    const rows = doc().map((r) =>
      r.id === 'm' ? { ...r, orders: { layers: ['p', 'f', 'n', 'h1', 'h2', 'h3', 'h4', 'g'] } } : r,
    );
    const hatch = (id: string, name: string, src?: string) =>
      row(id, `/maps/map/${id}`, 'hatch', {
        parent: 'm',
        values: { name },
        ...(src ? { refs: { source: { node: src } } } : {}),
      });
    rows.push(
      hatch('h1', 'Hatch', 'f'),
      hatch('h2', 'Ink', 'f'),
      hatch('h3', 'Shading', 'n'),
      hatch('h4', 'Loose'),
    );
    return rows;
  };
  const start = async (rows: Row[]) => {
    const r = mount(rows);
    await act(async () => {
      await r.mirror.start();
    });
    return r;
  };
  const names = (view: ReturnType<typeof mount>['view'], within?: string) => {
    const scope = within ? view.getByRole('group', { name: within }) : view.container;
    return Array.from(scope.querySelectorAll('[role="treeitem"]')).map((el) => el.textContent);
  };

  it('keeps hatch layers flat in the layer list and names the source in the tooltip', async () => {
    const { view } = await start(hatchDoc());
    const item = (name: string) =>
      view.getAllByRole('treeitem').find((el) => el.textContent === name) as HTMLElement;
    const list = view.getAllByRole('treeitem').filter((el) => !el.closest('[role="group"]'));
    expect(new Set(list.map((el) => (el as HTMLElement).style.paddingLeft)).size).toBe(2);
    expect(item('Hatch').title).toBe('Hatches Freeform 01');
    expect(item('Shading').title).toBe('Hatches Hex Noise 01');
    expect(item('Loose').title).toBe('');
  });

  it('lists the Hatching section by hatch, with each source under it', async () => {
    const { view } = await start(hatchDoc());
    // top first: Loose, Shading, Ink, Hatch
    expect(names(view, 'Hatching')).toEqual([
      'Loose',
      'Shading',
      'Hex Noise 01',
      'Ink',
      'Freeform 01',
      'Hatch',
      'Freeform 01',
    ]);
  });

  it('folds a hatch row, selects the layer on click, and gives only the list row the tab stop', async () => {
    const { view } = await start(hatchDoc());
    const section = view.getByRole('group', { name: 'Hatching' });
    fireEvent.click(within(section).getAllByRole('button', { name: 'Collapse' })[0]);
    expect(names(view, 'Hatching')).not.toContain('Hex Noise 01');
    fireEvent.click(within(section).getByText('Ink'));
    expect(selection.get()).toEqual({ kind: 'layer', id: 'h2' });
    const inks = view.getAllByRole('treeitem').filter((el) => el.textContent === 'Ink');
    expect(inks.map((el) => el.tabIndex)).toEqual([0, -1]);
    expect(section.contains(inks[1])).toBe(true);
  });

  it('switches the Hatching section to by source', async () => {
    const { view } = await start(hatchDoc());
    fireEvent.click(view.getByRole('button', { name: 'By source' }));
    expect(names(view, 'Hatching')).toEqual([
      'Hex Noise 01',
      'Shading',
      'Freeform 01',
      'Ink',
      'Hatch',
      'Loose',
    ]);
    fireEvent.click(view.getByRole('button', { name: 'By hatch' }));
    expect(names(view, 'Hatching')[0]).toBe('Loose');
  });

  it('keeps one Hatching section over several maps, for the map that is drawn', async () => {
    const rows = hatchDoc().map((r) =>
      r.orders?.maps ? { ...r, orders: { ...r.orders, maps: ['m', 'far', 'bare'] } } : r,
    );
    const map = (id: string, name: string, layers: string[]) =>
      row(id, `/maps/${id}`, 'map', { values: { name }, orders: { layers } });
    rows.push(
      map('far', 'Far shore', ['far-hatch']),
      row('far-hatch', '/maps/far/hatch', 'hatch', { parent: 'far', values: { name: 'Cliffs' } }),
      map('bare', 'Bare', []),
    );
    const { view } = await start(rows);
    act(() => selection.selectMap('m'));
    expect(view.getAllByRole('group', { name: 'Hatching' })).toHaveLength(1);
    expect(names(view, 'Hatching')).toContain('Ink');
    act(() => selection.selectMap('far'));
    expect(names(view, 'Hatching')).toEqual(['Cliffs']);
    expect(view.getByText('Hatching on Far shore')).toBeTruthy();
    act(() => selection.selectMap('bare'));
    expect(view.queryByRole('group', { name: 'Hatching' })).toBeNull();
  });

  it('has no Hatching section without a hatch layer', async () => {
    const { view } = await start(doc());
    expect(view.queryByRole('group', { name: 'Hatching' })).toBeNull();
  });

  it('clears the selection when the context menu deletes, as the menu’s Delete does', async () => {
    const { view, ran } = await start(doc());
    fireEvent.contextMenu(view.getByText('Freeform 01'));
    expect(selection.get()).toEqual({ kind: 'layer', id: 'f' });
    await act(async () => {
      fireEvent.click(await view.findByRole('menuitem', { name: 'Delete' }));
    });
    expect(ran).toEqual([{ id: 'edit.delete', payload: { at: '/maps/map/freeform' } }]);
    expect(selection.get()).toEqual({ kind: 'none' });
  });

  it('lists the campaign, its map and the layers top first, and selects on click', async () => {
    const { view, mirror } = mount();
    await act(async () => {
      await mirror.start();
    });
    const items = view.getAllByRole('treeitem').map((el) => el.textContent);
    expect(items).toEqual([
      'Westmarch',
      'Map 01',
      'Hex Grid',
      'Hex Noise 01',
      'Freeform 01',
      'Paper',
    ]);

    fireEvent.click(view.getByText('Freeform 01'));
    expect(selection.get()).toEqual({ kind: 'layer', id: 'f' });
  });

  it('lists the furniture in its own section above the layers, and selects it', async () => {
    const { view, mirror } = mount(withTitles());
    await act(async () => {
      await mirror.start();
    });
    const items = view.getAllByRole('treeitem').map((el) => el.textContent);
    expect(items).toEqual([
      'Westmarch',
      'Map 01',
      'Title 02',
      'Title 01',
      'Hex Grid',
      'Hex Noise 01',
      'Freeform 01',
      'Paper',
    ]);
    const group = view.getByRole('group', { name: 'Furniture' });
    expect(group.textContent).toBe('Title 02Title 01');
    fireEvent.click(view.getByText('Title 01'));
    expect(selection.get()).toEqual({ kind: 'layer', id: 't1' });
  });

  it('has no furniture section on a map without furniture', async () => {
    const { view, mirror } = mount();
    await act(async () => {
      await mirror.start();
    });
    expect(view.queryByRole('group', { name: 'Furniture' })).toBeNull();
  });

  it('folds a locations layer, and opens it for a place picked on the map', async () => {
    const rows = doc()
      .map((r) => (r.id === 'm' ? { ...r, orders: { layers: ['p', 'l', 'g'] } } : r))
      .concat([
        row('l', '/maps/map/locations', 'locations', {
          parent: 'm',
          values: { name: 'Furniture', visible: true },
          orders: { locations: ['bed'] },
        }),
        row('bed', '/maps/map/locations/bed', 'location', {
          parent: 'l',
          values: { name: 'Bed', visible: true },
        }),
      ]);
    const { view, mirror } = mount(rows);
    await act(async () => {
      await mirror.start();
    });
    const layer = () => view.getByRole('treeitem', { name: /Furniture/ });
    const fold = (name: string) => within(layer()).getByLabelText(name);
    await act(async () => {
      fireEvent.click(fold('Collapse'));
    });
    expect(view.queryByText('Bed')).toBeNull();
    await act(async () => {
      selection.selectLayer('bed');
    });
    expect(view.getByText('Bed')).toBeTruthy();
    // it folds again with the place still selected
    await act(async () => {
      fireEvent.click(fold('Collapse'));
    });
    expect(view.queryByText('Bed')).toBeNull();
    expect(fold('Expand')).toBeTruthy();
  });

  it('shows a hidden layer with the eye, as one command', async () => {
    const { view, mirror, ran } = mount();
    await act(async () => {
      await mirror.start();
    });
    await act(async () => {
      fireEvent.click(view.getByLabelText('Show Hex Noise 01'));
    });
    expect(ran).toEqual([
      { id: 'node.set-visible', payload: { at: '/maps/map/hex-noise', visible: true } },
    ]);
  });

  it('in a booklet lists the pages, each with its map, then the maps on no page', async () => {
    const { view, mirror } = mount(booklet());
    await act(async () => {
      await mirror.start();
    });
    const items = view.getAllByRole('treeitem').map((el) => el.textContent);
    expect(items).toEqual([
      'Westmarch',
      'Cover',
      'Page 01',
      'Map 01',
      'Hex Grid',
      'Hex Noise 01',
      'Freeform 01',
      'Paper',
      'Page 02',
      'Back',
      'Map 02',
    ]);
    expect(view.getByRole('group', { name: 'Not on a page' }).textContent).toContain('Map 02');
    fireEvent.click(view.getByText('Page 02'));
    expect(selection.get()).toEqual({ kind: 'page', id: 'p2' });
  });
});
