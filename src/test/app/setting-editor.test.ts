import {
  createChannel,
  createMirror,
  type PomBackend,
  PomProvider,
  type Row,
} from '@preset.nz/pom';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { createElement } from 'react';
import { ChannelProvider } from '@/app/document';
import { PaletteStrip } from '@/app/inspector/palette-strip';
import { OWN, readRefs, settingOptions } from '@/app/inspector/schema';
import { terrainChoices } from '@/app/inspector/setting-editor';
import schema from '../schema.json';

const RED = [1, 0, 0, 1];
const BLUE = [0, 0, 1, 1];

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
  row('maps', '/maps', 'category', { role: 'category', orders: { maps: ['m'] } }),
  row('c', '/campaign/campaign', 'campaign', { refs: { palette: { node: 'p' } } }),
  row('m', '/maps/map', 'map', { values: { name: 'Landing' } }),
  row('p', '/themes/doom-forge', 'palette', {
    values: {
      name: 'Doom Forge',
      gridLine: RED,
      background: BLUE,
      terrains: [
        { id: 'mires', baseType: 'water', traits: [], name: 'Blood Mires', colour: RED },
        { id: 'bone', baseType: 'plains', traits: [], name: 'Bone Fields', colour: BLUE },
      ],
    },
  }),
];

const SHARED = ['terrain:mires', 'role:gridLine', 'role:primary'];

/** The strip over a mirror of `rows`, with every command it runs recorded. */
async function strip(facts: { locked: boolean; maps?: string[] }) {
  const run = vi.fn(async (..._: unknown[]) => 'nothing' as const);
  const backend: PomBackend = {
    connect: async () => null,
    view: async () => ({
      seq: 0,
      generation: 0,
      schema: schema as never,
      rows,
      projection: {
        settings: {
          p: {
            locked: facts.locked,
            maps: facts.maps ?? ['Landing'],
            uses: {
              'terrain:mires': SHARED,
              'role:gridLine': SHARED,
              'terrain:bone': ['terrain:bone'],
            },
          },
        },
      },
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
    begin: async () => 1,
    end: async () => undefined,
    cancel: async () => undefined,
    onUpdate: async () => () => undefined,
    onStatus: async () => () => undefined,
  };
  const mirror = createMirror(backend);
  const channel = createChannel(backend);
  await mirror.start();
  render(
    createElement(
      PomProvider,
      { mirror },
      createElement(ChannelProvider, { channel }, createElement(PaletteStrip)),
    ),
  );
  return run;
}

const click = (name: string | RegExp) =>
  act(async () => {
    fireEvent.click(screen.getByRole('button', { name }));
  });

const hex = (value: string) =>
  act(async () => {
    const input = screen.getByRole('textbox', { name: 'Colour hex' });
    fireEvent.change(input, { target: { value } });
    fireEvent.blur(input);
  });

afterEach(cleanup);

describe('the strip’s lock', () => {
  it('marks a built-in’s copy and offers Make It Ours', async () => {
    await strip({ locked: true });
    expect(screen.getByRole('img', { name: 'Built in' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Make It Ours' })).toBeTruthy();
  });

  it('leaves a setting of one’s own unmarked', async () => {
    await strip({ locked: false });
    expect(screen.queryByRole('img', { name: 'Built in' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Make It Ours' })).toBeNull();
  });

  it('shows a locked terrain’s values with nothing to edit', async () => {
    await strip({ locked: true });
    await click(/Blood Mires/);
    expect(screen.getByText('Blood Mires', { selector: 'div' })).toBeTruthy();
    expect(screen.queryByRole('textbox', { name: 'Name' })).toBeNull();
    expect(screen.queryByText('Just This One')).toBeNull();
    expect(screen.getAllByRole('button', { name: 'Make It Ours' })).toHaveLength(1);
  });

  it('runs one command with the name asked for', async () => {
    const run = await strip({ locked: true });
    await click('Make It Ours');
    fireEvent.change(screen.getByRole('textbox', { name: 'Name' }), {
      target: { value: 'Our Forge' },
    });
    await click('Make It Ours');
    expect(run).toHaveBeenLastCalledWith(
      'setting.make-ours',
      { at: '/maps/map', name: 'Our Forge' },
      undefined,
    );
  });
});

describe('a terrain’s editor', () => {
  it('says how often the colour is used, and changes them all', async () => {
    const run = await strip({ locked: false });
    await click(/Blood Mires/);
    expect(screen.getByText('Used 3 times in this setting.')).toBeTruthy();
    expect((screen.getByRole('textbox', { name: 'Name' }) as HTMLInputElement).value).toBe(
      'Blood Mires',
    );
    expect(screen.getByRole('textbox', { name: 'Description' })).toBeTruthy();
    await hex('#00ff00');
    expect(run).toHaveBeenLastCalledWith(
      'setting.set-colour',
      { at: '/themes/doom-forge', slots: SHARED, colour: [0, 1, 0, 1] },
      undefined,
    );
  });

  it('changes just this one when asked', async () => {
    const run = await strip({ locked: false });
    await click(/Blood Mires/);
    await act(async () => {
      fireEvent.click(screen.getByRole('checkbox'));
    });
    await hex('#00ff00');
    expect(run.mock.lastCall?.[1]).toMatchObject({ slots: ['terrain:mires'] });
  });

  it('coalesces the typing of a name', async () => {
    const run = await strip({ locked: false });
    await click(/Bone Fields/);
    expect(screen.queryByText(/^Used /)).toBeNull();
    await act(async () => {
      fireEvent.change(screen.getByRole('textbox', { name: 'Name' }), {
        target: { value: 'Ash' },
      });
    });
    expect(run).toHaveBeenLastCalledWith(
      'setting.set-terrain',
      { at: '/themes/doom-forge', id: 'bone', key: 'name', value: 'Ash' },
      'p:terrain:bone:name',
    );
  });

  it('has a symbol, its type’s until one is picked', async () => {
    await strip({ locked: false });
    await click(/Bone Fields/);
    expect(screen.getByText('Symbol')).toBeTruthy();
    expect(screen.getAllByText('By type').length).toBeGreaterThan(0);
    expect(terrainChoices({ schema: schema as never }, 'symbol')).toEqual([
      'none',
      'waves',
      'stones',
      'dots',
      'tufts',
    ]);
    expect(terrainChoices({ schema: schema as never }, 'baseType')).toContain('water');
  });

  it('names the maps when more than one follows', async () => {
    await strip({ locked: false, maps: ['Landing', 'The Drift'] });
    await click(/Bone Fields/);
    expect(screen.getByText('Used by Landing, The Drift.')).toBeTruthy();
  });
});

describe('a role’s editor', () => {
  it('has only its colour', async () => {
    const run = await strip({ locked: false });
    await click('Grid');
    expect(screen.getByRole('textbox', { name: 'Colour hex' })).toBeTruthy();
    expect(screen.queryByRole('textbox', { name: 'Name' })).toBeNull();
    expect(screen.queryByRole('textbox', { name: 'Description' })).toBeNull();
    // opening it picks no brush and sets nothing
    expect(run).not.toHaveBeenCalled();
  });
});

describe('the Setting menu', () => {
  const own = [{ id: 'o', name: 'Our Forge' }];

  it('lists ours above the built-ins', () => {
    const options = settingOptions(['Doom Forge', 'Space Opera'], true, 'Our Forge', own);
    expect(options.map((o) => o.label)).toEqual([
      "Campaign's (Our Forge)",
      'Our Forge',
      'Doom Forge',
      'Space Opera',
    ]);
    expect(options[1].value).toBe(`${OWN}o`);
  });

  it('tells an edited built-in from the built-in', () => {
    const options = settingOptions(['Doom Forge'], false, null, [{ id: 'o', name: 'Doom Forge' }]);
    expect(options.map((o) => o.label)).toEqual(['Doom Forge (Edited)', 'Doom Forge']);
  });

  it('reads a setting of one’s own as its node, a built-in as its name', () => {
    const source = (locked: boolean) => ({
      node: () => ({ values: { name: 'Doom Forge' } }),
      projection: { settings: { o: { locked, uses: {}, maps: [] } } },
    });
    const read = (locked: boolean) =>
      readRefs({ palette: { node: 'o' } }, ['palette'], 'campaign', source(locked)).palette;
    expect(read(true)).toBe('Doom Forge');
    expect(read(false)).toBe(`${OWN}o`);
  });
});
