import type { Channel, Mirror } from '@preset.nz/pom';
import { describe, expect, it, vi } from 'vitest';
import { scopeOf, showsLayout } from '@/app/inspector/inspector';

const values = [{ key: 'renderMode', kind: 'choice', choices: ['paint', 'texture-fill'] }];

function setup(run: (id: string, payload: unknown) => Promise<unknown>) {
  const channel = { run: vi.fn(run) } as unknown as Channel;
  const mirror = {
    node: () => ({
      path: '/maps/map/layers/freeform',
      values: { renderMode: 'texture-fill' },
      refs: { texture: { file: '/img/a.png' } },
    }),
  } as unknown as Mirror;
  const scope = scopeOf('freeform', values, ['texture']);
  return { scope, ctx: { channel, mirror }, channel };
}

describe('the texture field in the inspector scope', () => {
  it('reads the reference as the path written', () => {
    const { scope, ctx } = setup(async () => 'nothing');
    expect(scope.read({ id: 'n' }, ctx)).toMatchObject({ texture: '/img/a.png' });
  });

  it('runs freeform.set-texture with the path, and null to clear', async () => {
    const { scope, ctx, channel } = setup(async () => 'nothing');
    expect(await scope.write?.('texture', '/img/b.png', { id: 'n' }, ctx)).toBeUndefined();
    expect(channel.run).toHaveBeenLastCalledWith('freeform.set-texture', {
      at: '/maps/map/layers/freeform',
      file: '/img/b.png',
    });
    await scope.write?.('texture', null, { id: 'n' }, ctx);
    expect(channel.run).toHaveBeenLastCalledWith('freeform.set-texture', {
      at: '/maps/map/layers/freeform',
      file: null,
    });
  });

  it('hands a refusal back to the field as its message', async () => {
    const { scope, ctx } = setup(async () => {
      throw 'the file isnt a PNG, JPEG or WebP image';
    });
    expect(await scope.write?.('texture', '/img/x.txt', { id: 'n' }, ctx)).toEqual({
      error: 'the file isnt a PNG, JPEG or WebP image',
    });
  });

  it('leaves other values on value.set', async () => {
    const { scope, ctx, channel } = setup(async () => 'nothing');
    await scope.write?.('renderMode', 'paint', { id: 'n' }, ctx);
    expect(channel.run).toHaveBeenCalledWith('value.set', {
      at: '/maps/map/layers/freeform',
      key: 'renderMode',
      value: 'paint',
    });
  });
});

describe('the compass style in the inspector scope', () => {
  const compass = [
    { key: 'style', kind: 'choice', choices: ['mark', 'arrow', 'cross'] },
    { key: 'labels', kind: 'choice', choices: ['cardinal', 'north-only', 'none'] },
  ];

  function compassSetup() {
    const channel = { run: vi.fn(async () => 'nothing') } as unknown as Channel;
    const mirror = { node: () => ({ path: '/maps/map/compass', values: {} }) } as unknown as Mirror;
    return { scope: scopeOf('compass', compass, []), ctx: { channel, mirror }, channel };
  }

  it('runs compass.set-style, so the labels reset in the same step', async () => {
    const { scope, ctx, channel } = compassSetup();
    await scope.write?.('style', 'cross', { id: 'k' }, ctx);
    expect(channel.run).toHaveBeenLastCalledWith('compass.set-style', {
      at: '/maps/map/compass',
      style: 'cross',
    });
  });

  it('leaves the labels on value.set', async () => {
    const { scope, ctx, channel } = compassSetup();
    await scope.write?.('labels', 'none', { id: 'k' }, ctx);
    expect(channel.run).toHaveBeenLastCalledWith('value.set', {
      at: '/maps/map/compass',
      key: 'labels',
      value: 'none',
    });
  });
});

describe('the setting field in the inspector scope', () => {
  const names = ['Doom Forge', 'Sunken Realm'];
  const themes: Record<string, unknown> = {
    t1: { values: { name: 'Doom Forge' } },
    t2: { values: { name: 'Sunken Realm' } },
  };

  function settingSetup(type: 'map' | 'campaign', palette?: { node: string }) {
    const channel = { run: vi.fn(async () => 'nothing') } as unknown as Channel;
    const mirror = {
      node: (id: string) => themes[id] ?? { path: `/${type}`, values: {}, refs: { palette } },
      nodeAt: () => ({ refs: { palette: { node: 't1' } } }),
    } as unknown as Mirror;
    const scope = scopeOf(type, [{ key: 'description', kind: 'text' }], ['palette'], names);
    return { scope, ctx: { channel, mirror }, channel };
  }

  it('reads the name of the theme the reference points at', () => {
    const { scope, ctx } = settingSetup('map', { node: 't2' });
    expect(scope.read({ id: 'm' }, ctx)).toMatchObject({ palette: 'Sunken Realm' });
  });

  it('reads a map without a reference as following the campaign', () => {
    const { scope, ctx } = settingSetup('map');
    expect(scope.read({ id: 'm' }, ctx)).toMatchObject({ palette: '__follow__' });
  });

  it("offers the catalogue's names, a map's led by the follow entry naming the campaign's", () => {
    const { scope, ctx } = settingSetup('map');
    const field = scope.schema.groups[0]?.rows.find((r) => 'id' in r && r.id === 'palette') as {
      label: string;
      optionsProvider: (c: unknown) => { value: string; label: string }[];
    };
    expect(field.label).toBe('Setting');
    expect(field.optionsProvider(ctx).map((o) => o.label)).toEqual([
      "Campaign's (Doom Forge)",
      'Doom Forge',
      'Sunken Realm',
    ]);
    const campaign = settingSetup('campaign').scope.schema.groups[0]?.rows.find(
      (r) => 'id' in r && r.id === 'palette',
    ) as typeof field;
    expect(campaign.optionsProvider(ctx).map((o) => o.label)).toEqual(names);
  });

  it('places the field after Description', () => {
    const { scope } = settingSetup('campaign');
    expect(scope.schema.groups[0]?.rows.map((r) => (r as { id: string }).id)).toEqual([
      'description',
      'palette',
    ]);
  });

  it('runs palette.use with the name, and with no preset to follow', async () => {
    const { scope, ctx, channel } = settingSetup('map', { node: 't1' });
    await scope.write?.('palette', 'Sunken Realm', { id: 'm' }, ctx);
    expect(channel.run).toHaveBeenLastCalledWith('palette.use', {
      at: '/map',
      preset: 'Sunken Realm',
    });
    await scope.write?.('palette', '__follow__', { id: 'm' }, ctx);
    expect(channel.run).toHaveBeenLastCalledWith('palette.use', { at: '/map' });
  });
});

describe("the hatch layer's Source field", () => {
  const rows: Record<string, unknown> = {
    m: { type: 'map', orders: { layers: ['p', 'f', 'n', 'f2', 'np', 'h', 'hn', 'g'] } },
    f: { type: 'freeform', parent: 'm', path: '/maps/map/freeform', values: { name: 'Hills' } },
    n: { type: 'hex-noise', parent: 'm', values: { name: 'Noise', mode: 'shape' } },
    np: { type: 'hex-noise', parent: 'm', values: { name: 'Marsh noise', mode: 'paint' } },
    hn: {
      type: 'hatch',
      parent: 'm',
      path: '/maps/map/hatch-3',
      values: {},
      refs: { source: { node: 'n' } },
    },
    f2: { type: 'freeform', parent: 'm', path: '/maps/map/freeform-2', values: { name: 'Rivers' } },
    h: {
      type: 'hatch',
      parent: 'm',
      path: '/maps/map/hatch',
      values: {},
      refs: { source: { node: 'f' } },
    },
    hd: { type: 'hatch', parent: 'm', path: '/maps/map/hatch-2', values: {}, refs: {} },
    other: {
      type: 'freeform',
      parent: 'm2',
      path: '/maps/map-2/freeform',
      values: { name: 'Elsewhere' },
    },
    m2: { type: 'map', orders: { layers: ['other'] } },
  };
  const mirror = { node: (id: string) => rows[id] } as unknown as Mirror;
  const run = vi.fn(async () => 'nothing');
  const channel = { run } as unknown as Channel;
  const scope = scopeOf('hatch', [], ['source']);
  const field = scope.schema.groups[0]?.rows[0];
  const optionsFor = (target: string) =>
    (field as { optionsProvider: (c: unknown) => unknown }).optionsProvider({
      mirror,
      channel,
      target,
    });

  it('leads the panel as a select named Source', () => {
    expect(field).toMatchObject({ kind: 'select', id: 'source', label: 'Source' });
  });

  it("offers the map's freeform and hex noise layers by name, top first, and no None while linked", () => {
    expect(optionsFor('h')).toEqual([
      { value: 'np', label: 'Marsh noise' },
      { value: 'f2', label: 'Rivers' },
      { value: 'n', label: 'Noise' },
      { value: 'f', label: 'Hills' },
    ]);
  });

  it('offers None, first, on a disconnected layer', () => {
    expect(optionsFor('hd')).toEqual([
      { value: '__none__', label: 'None' },
      { value: 'np', label: 'Marsh noise' },
      { value: 'f2', label: 'Rivers' },
      { value: 'n', label: 'Noise' },
      { value: 'f', label: 'Hills' },
    ]);
  });

  it('lists a shape-mode noise layer as a source, linked or not', () => {
    expect(optionsFor('hn')).toEqual([
      { value: 'np', label: 'Marsh noise' },
      { value: 'f2', label: 'Rivers' },
      { value: 'n', label: 'Noise' },
      { value: 'f', label: 'Hills' },
    ]);
    expect(scope.read({ id: 'hn' }, { mirror, channel })).toMatchObject({ source: 'n' });
  });

  it('reads the linked layer, or None; a deleted source reads as None', () => {
    expect(scope.read({ id: 'h' }, { mirror, channel })).toMatchObject({ source: 'f' });
    expect(scope.read({ id: 'hd' }, { mirror, channel })).toMatchObject({ source: '__none__' });
    const gone = { node: (id: string) => (id === 'f' ? undefined : rows[id]) } as unknown as Mirror;
    expect(scope.read({ id: 'h' }, { mirror: gone, channel })).toMatchObject({
      source: '__none__',
    });
  });

  it("runs hatch.link with the layer's path and the source's path", async () => {
    expect(await scope.write?.('source', 'f2', { id: 'hd' }, { mirror, channel })).toBeUndefined();
    expect(run).toHaveBeenLastCalledWith('hatch.link', {
      at: '/maps/map/hatch-2',
      source: '/maps/map/freeform-2',
    });
  });

  it('hands a refusal back as the field message, and never runs for None', async () => {
    const refusing = {
      run: vi.fn(async () => {
        throw 'a hatch layer and its source are on the same map';
      }),
    } as unknown as Channel;
    expect(
      await scope.write?.('source', 'other', { id: 'hd' }, { mirror, channel: refusing }),
    ).toEqual({
      error: 'a hatch layer and its source are on the same map',
    });
    run.mockClear();
    await scope.write?.('source', '__none__', { id: 'hd' }, { mirror, channel });
    expect(run).not.toHaveBeenCalled();
  });
});

describe('the layout field (epic 32 story 4b)', () => {
  it('is a map’s while it is on no page, and a page’s while it has a map', () => {
    expect(showsLayout('map', undefined)).toBe(true);
    expect(showsLayout('map', 'map-full')).toBe(false);
    expect(showsLayout('page', 'map-full')).toBe(true);
    expect(showsLayout('page', undefined)).toBe(false);
    expect(showsLayout('freeform', undefined)).toBe(true);
  });

  it('reads an old page’s as the one it prints with, and writes it on the page', () => {
    const channel = { run: vi.fn(async () => 'nothing') } as unknown as Channel;
    const mirror = {
      node: () => ({
        id: 'p',
        type: 'page',
        path: '/pages/page',
        values: { layout: 'map-top' },
        refs: { map: { node: 'm' } },
      }),
      projection: { placed: { m: 'map-bottom' } },
    } as unknown as Mirror;
    const scope = scopeOf(
      'page',
      [{ key: 'layout', kind: 'choice', choices: ['map-top', 'map-bottom'] }],
      ['map'],
    );
    expect(scope.read({ id: 'p' }, { channel, mirror })).toMatchObject({ layout: 'map-bottom' });
    scope.write?.('layout', 'map-top', { id: 'p' }, { channel, mirror });
    expect(channel.run).toHaveBeenLastCalledWith('value.set', {
      at: '/pages/page',
      key: 'layout',
      value: 'map-top',
    });
  });
});
