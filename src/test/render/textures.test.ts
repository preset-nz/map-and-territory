import { describe, expect, it, vi } from 'vitest';
import { createTextureLoader, texturePaths } from '@/app/scene/textures';
import type { SceneFrame } from '@/render/types';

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
