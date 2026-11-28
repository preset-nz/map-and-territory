import { describe, expect, it } from 'vitest';
import { createDeltaDecoder, createDeltaEncoder } from '@/render/delta';
import type { SceneFrame } from '@/render/types';

const frame = (over: Partial<SceneFrame> = {}): SceneFrame => ({
  size: { w: 100, h: 80 },
  pixelRatio: 2,
  paper: { size: { w: 1200, h: 750 }, color: '#fff' },
  camera: { x: 0, y: 0, zoom: 1 },
  layers: [
    { id: 'a', type: 'paper', visible: true, state: { color: '#fff', aspect: '16:10' } },
    { id: 'b', type: 'image', visible: true, state: { file: 'a.png' } },
  ],
  palette: { terrain: {}, grid: { line: '#000' } } as never,
  ...over,
});

describe('delta frames', () => {
  it('sends everything first, then only state whose key changed', () => {
    const enc = createDeltaEncoder();
    const f = frame();
    const first = enc.encode(f);
    expect(first?.layers.every((l) => 'state' in l)).toBe(true);
    expect(first?.palette).toBe(f.palette);

    const b2 = { file: 'b.png' };
    const second = enc.encode(
      frame({ layers: [f.layers[0], { ...f.layers[1], state: b2 }], palette: f.palette }),
    );
    expect('state' in (second?.layers[0] ?? {})).toBe(false);
    expect(second?.layers[1].state).toBe(b2);
    expect(second && 'palette' in second && second.palette !== undefined).toBe(false);
  });

  it('does not send a state replaced by an equal copy, and skips the frame', () => {
    const enc = createDeltaEncoder();
    const f = frame();
    enc.encode(f);
    const copy = frame({
      layers: f.layers.map((l) => ({ ...l, state: { ...(l.state as object) } })),
      palette: f.palette,
    });
    expect(enc.encode(copy)).toBeNull();
  });

  it('skips a frame that would draw the same', () => {
    const enc = createDeltaEncoder();
    const f = frame();
    enc.encode(f);
    expect(enc.encode(frame({ layers: f.layers, palette: f.palette }))).toBeNull();
  });

  it('redraws for camera, visibility, order and palette changes', () => {
    const enc = createDeltaEncoder();
    const f = frame();
    enc.encode(f);
    const same = { layers: f.layers, palette: f.palette };
    expect(enc.encode(frame({ ...same, camera: { x: 5, y: 0, zoom: 1 } }))).not.toBeNull();
    expect(
      enc.encode(
        frame({
          ...same,
          layers: [f.layers[0], { ...f.layers[1], visible: false }],
          camera: { x: 5, y: 0, zoom: 1 },
        }),
      ),
    ).not.toBeNull();
    expect(
      enc.encode(frame({ palette: undefined, layers: [f.layers[1], f.layers[0]] })),
    ).not.toBeNull();
  });

  it('decodes back to the same frame and drops removed ids', () => {
    const enc = createDeltaEncoder();
    const dec = createDeltaDecoder();
    const f = frame();
    expect(dec.decode(enc.encode(f) as never)).toEqual(f);
    const g = frame({ layers: [f.layers[1]], palette: f.palette });
    expect(dec.decode(enc.encode(g) as never)).toEqual(g);
    const h = frame({ layers: [f.layers[1], f.layers[0]], palette: f.palette });
    // `a` returned after being dropped, so its state is sent again
    expect(dec.decode(enc.encode(h) as never)).toEqual(h);
  });

  it('tells a layer’s two entries apart by pass, with the pass on the wire and no suffixed id', () => {
    const enc = createDeltaEncoder();
    const dec = createDeltaDecoder();
    const state = { locations: [] };
    const layers = [
      { id: 'a', type: 'paper', visible: true, state: { color: '#fff', aspect: '16:10' } },
      { id: 'loc', type: 'locations', visible: true, state },
      { id: 'loc', type: 'locations', visible: true, state, pass: 'over-grid' as const },
    ];
    const first = enc.encode(frame({ layers }));
    expect(first?.layers.map((l) => [l.id, l.pass])).toEqual([
      ['a', undefined],
      ['loc', undefined],
      ['loc', 'over-grid'],
    ]);
    expect(first?.layers.every((l) => 'state' in l)).toBe(true);
    expect(dec.decode(first as never).layers[2]).toMatchObject({ id: 'loc', pass: 'over-grid' });
    // equal content: nothing to send; the second entry's state is still there after a change below
    const changed = layers.map((l, i) => (i === 0 ? { ...l, visible: false } : l));
    const next = enc.encode(frame({ layers: changed }));
    expect(next?.layers.some((l) => 'state' in l)).toBe(false);
    const whole = dec.decode(next as never);
    expect(whole.layers[2].state).toBe(state);
    expect(whole.layers[1].state).toBe(state);
  });
});
