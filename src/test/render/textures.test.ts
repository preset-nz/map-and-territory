import { describe, expect, it, vi } from 'vitest';
import {
  createTextureLoader,
  iconKey,
  imageKeys,
  tauriTextureLoader,
  texturePaths,
} from '@/app/scene/textures';
import { insidesOf } from '@/layers/adapters/location-icon';
import type { SceneFrame } from '@/render/types';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

const frame = (...textures: (string | undefined)[]): SceneFrame => ({
  size: { w: 1, h: 1 },
  pixelRatio: 1,
  paper: { size: { w: 1200, h: 750 }, color: '#fff' },
  camera: { x: 0, y: 0, zoom: 1 },
  layers: textures.map((texture, i) => ({
    id: `l${i}`,
    type: 'freeform',
    visible: true,
    state: { texture },
  })),
});

const tick = () => new Promise((r) => setTimeout(r, 0));

describe('texture loader', () => {
  it('names each referenced path once', () => {
    expect(texturePaths(frame('a.png', undefined, 'a.png', '/b.png'))).toEqual(['a.png', '/b.png']);
  });

  it('loads a path once and sends the bitmap', async () => {
    const bmp = {} as ImageBitmap;
    const deps = {
      load: vi.fn(async () => new ArrayBuffer(1)),
      decode: vi.fn(async () => bmp),
      send: vi.fn(),
      drop: vi.fn(),
    };
    const loader = createTextureLoader(deps);
    loader.want(frame('a.png'));
    loader.want(frame('a.png'));
    expect(loader.status('a.png')).toBe('loading');
    await tick();
    expect(deps.load).toHaveBeenCalledTimes(1);
    expect(deps.send).toHaveBeenCalledWith('a.png', bmp);
    expect(loader.status('a.png')).toBe('ready');
  });

  it('settles ready once every named texture is handed over or has failed', async () => {
    let release = () => {};
    const send = vi.fn();
    const load = vi.fn((path: string) =>
      path === 'slow.png'
        ? new Promise<ArrayBuffer>((r) => {
            release = () => r(new ArrayBuffer(1));
          })
        : Promise.reject(new Error('gone')),
    );
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    const loader = createTextureLoader({
      load,
      decode: async () => ({}) as ImageBitmap,
      send,
      drop: vi.fn(),
    });
    let settled = false;
    const ready = loader.ready(frame('slow.png', 'gone.png')).then(() => {
      settled = true;
    });
    await tick();
    expect(settled).toBe(false);
    release();
    await ready;
    expect(send).toHaveBeenCalledWith('slow.png', expect.anything());
    // known already: nothing to wait for
    await loader.ready(frame('slow.png'));
    expect(load).toHaveBeenCalledTimes(2);
  });

  it('marks a failed path missing and tries again after retry', async () => {
    const load = vi
      .fn()
      .mockRejectedValueOnce(new Error('gone'))
      .mockResolvedValue(new ArrayBuffer(1));
    const send = vi.fn();
    const loader = createTextureLoader({
      load,
      decode: async () => ({}) as ImageBitmap,
      send,
      drop: vi.fn(),
    });
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    loader.want(frame('a.png'));
    await tick();
    expect(loader.status('a.png')).toBe('missing');
    loader.want(frame('a.png'));
    expect(load).toHaveBeenCalledTimes(1);
    loader.retry('a.png');
    loader.want(frame('a.png'));
    await tick();
    expect(send).toHaveBeenCalledTimes(1);
  });

  it('retries every missing path when told, and says whether there were any', async () => {
    const load = vi
      .fn()
      .mockRejectedValueOnce(new Error('gone'))
      .mockResolvedValue(new ArrayBuffer(1));
    const send = vi.fn();
    const loader = createTextureLoader({
      load,
      decode: async () => ({}) as ImageBitmap,
      send,
      drop: vi.fn(),
    });
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    loader.want(frame('a.png'));
    await tick();
    expect(loader.retryMissing()).toBe(true);
    loader.want(frame('a.png'));
    await tick();
    expect(send).toHaveBeenCalledTimes(1);
    expect(loader.retryMissing()).toBe(false);
  });

  const nine = Array.from({ length: 9 }, (_, i) => `${i}.png`);
  const counting = () => ({
    load: vi.fn(async () => new ArrayBuffer(1)),
    decode: async () => ({}) as ImageBitmap,
    send: vi.fn(),
    drop: vi.fn(),
  });

  it('keeps every image a map names, however many', async () => {
    const deps = counting();
    const loader = createTextureLoader(deps);
    loader.want(frame(...nine));
    await tick();
    expect(deps.send).toHaveBeenCalledTimes(9);
    expect(deps.drop).not.toHaveBeenCalled();
  });

  it('lets the image named longest ago go, and loads it again when a map names it', async () => {
    const deps = counting();
    const loader = createTextureLoader(deps);
    loader.want(frame(...nine.slice(0, 8)));
    await tick();
    loader.want(frame('0.png'));
    loader.want(frame('8.png'));
    await tick();
    expect(deps.drop.mock.calls).toEqual([['1.png']]);
    loader.want(frame('1.png'));
    await tick();
    expect(deps.load).toHaveBeenCalledTimes(10);
    expect(deps.send).toHaveBeenLastCalledWith('1.png', expect.anything());
  });

  it("keeps the screen's images while a map that isn't on screen is exported", async () => {
    const deps = counting();
    const loader = createTextureLoader(deps);
    loader.want(frame('screen.png'));
    await tick();
    await loader.ready(frame(...nine));
    expect(deps.drop).not.toHaveBeenCalled();
  });
});

/** A frame whose locations layer (both its passes) holds a place per icon path. */
const places = (...icons: (string | undefined)[]): SceneFrame => {
  const layer = {
    id: 'l',
    type: 'locations',
    visible: true,
    state: { locations: icons.map((icon, i) => ({ id: `p${i}`, icon })) },
  };
  return { ...frame(), layers: [layer, { ...layer, pass: 'over-grid' }] };
};

describe('loading icons', () => {
  const twelve = Array.from({ length: 12 }, (_, i) => `${i}.svg`);

  it('keys an icon apart from a texture of the same path, each named once', () => {
    const both = places('a.png', 'a.png', undefined);
    both.layers.push(...frame('a.png').layers);
    expect(imageKeys(both)).toEqual(['a.png', iconKey('a.png')]);
  });

  it('loads an unlisted layer’s insides beside each icon, from Rust by the same file', async () => {
    const listed = places('a.svg');
    expect(imageKeys(listed)).toEqual([iconKey('a.svg')]);
    const layer = listed.layers[0]!;
    const unlisted = {
      ...listed,
      layers: [{ ...layer, state: { ...layer.state, listed: false } }],
    };
    expect(imageKeys(unlisted)).toEqual([iconKey('a.svg'), iconKey(insidesOf('a.svg'))]);

    invoke.mockReset();
    invoke.mockResolvedValue(new ArrayBuffer(1));
    vi.stubGlobal('createImageBitmap', async () => ({}));
    const icon = vi.fn();
    const loader = tauriTextureLoader({
      texture: vi.fn(),
      dropTexture: vi.fn(),
      icon,
      dropIcon: vi.fn(),
    });
    await loader.ready(unlisted);
    vi.unstubAllGlobals();
    expect(invoke.mock.calls).toEqual([
      ['icon_bytes', { file: 'a.svg' }],
      ['icon_bytes', { file: 'a.svg', inside: true }],
    ]);
    expect(icon.mock.calls.map(([name]) => name)).toEqual(['a.svg', insidesOf('a.svg')]);
  });

  it('brings twelve different icons, and an export waits for them', async () => {
    const release: (() => void)[] = [];
    const send = vi.fn();
    const drop = vi.fn();
    const loader = createTextureLoader({
      load: () => new Promise((r) => release.push(() => r(new ArrayBuffer(1)))),
      decode: async () => ({}) as ImageBitmap,
      send,
      drop,
    });
    let settled = false;
    const ready = loader.ready(places(...twelve)).then(() => {
      settled = true;
    });
    for (const r of release.slice(0, 11)) r();
    await tick();
    expect(settled).toBe(false);
    release[11]?.();
    await ready;
    expect(send.mock.calls.map(([key]) => key)).toEqual(twelve.map(iconKey));
    expect(drop).not.toHaveBeenCalled();
  });

  it('loads only what is new after an edit, and a changed path at once', async () => {
    const load = vi.fn(async () => new ArrayBuffer(1));
    const loader = createTextureLoader({
      load,
      decode: async () => ({}) as ImageBitmap,
      send: vi.fn(),
      drop: vi.fn(),
    });
    loader.want(places('a.svg', 'b.svg'));
    await tick();
    loader.want(places('a.svg', 'b.svg'));
    expect(load).toHaveBeenCalledTimes(2);
    loader.want(places('a.svg', 'c.svg'));
    expect(load).toHaveBeenLastCalledWith(iconKey('c.svg'));
    // undone: the image is still there
    loader.want(places('a.svg', 'b.svg'));
    expect(load).toHaveBeenCalledTimes(3);
  });

  it('asks Rust for icon bytes and tells the renderer of a missing file', async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    vi.stubGlobal('createImageBitmap', async () => ({}) as ImageBitmap);
    invoke.mockImplementation(async (_command: string, { file }: { file: string }) => {
      if (file.startsWith('gone')) throw new Error('gone');
      return new ArrayBuffer(1);
    });
    const sink = { texture: vi.fn(), dropTexture: vi.fn(), icon: vi.fn(), dropIcon: vi.fn() };
    const both = places('a.png', 'gone.svg');
    both.layers.push(...frame('a.png', 'gone.png').layers);
    await tauriTextureLoader(sink).ready(both);
    expect(invoke.mock.calls.map(([command, { file }]) => `${command} ${file}`).sort()).toEqual([
      'icon_bytes a.png',
      'icon_bytes gone.svg',
      'texture_bytes a.png',
      'texture_bytes gone.png',
    ]);
    expect(sink.texture.mock.calls).toEqual([['a.png', expect.anything()]]);
    expect(sink.icon.mock.calls.sort()).toEqual([
      ['a.png', expect.anything()],
      ['gone.svg', null],
    ]);
    vi.unstubAllGlobals();
  });
});
