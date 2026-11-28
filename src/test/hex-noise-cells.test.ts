import { describe, expect, it } from 'vitest';
import { HexNoiseAdapter } from '@/layers/adapters/hex-noise';
import { hexTiles, offsetCenter } from '@/layers/hex-utils';
import { toPoint } from '@/lib/hex/layout';

// Rust derives the hexes a Hex Noise layer covers as axial coordinates (`noise.rs`); the tiling
// the adapter used to walk is in offset ones. The two have to land on the same pixels.

describe('offsetCenter', () => {
  for (const orientation of ['pointy', 'flat'] as const) {
    it(`puts an axial hex where hexTiles put it, and where toPoint does (${orientation})`, () => {
      const bounds = { w: 400, h: 300 };
      const center = { x: 200, y: 150 };
      const size = 17;
      let seen = 0;
      for (const tile of hexTiles({ size, orientation, center, bounds, padding: 2 })) {
        const { q: col, r: row } = tile.axial;
        // the offset coordinates as the axial hex Rust reports for them
        const axial =
          orientation === 'flat'
            ? { q: col, r: row - ((col - (col & 1)) >> 1) }
            : { q: col - ((row - (row & 1)) >> 1), r: row };
        expect(offsetCenter(axial, size, orientation, center)).toEqual(tile.center);
        const at = toPoint(axial, { size, orientation, origin: center });
        expect(at.x).toBeCloseTo(tile.center.x, 6);
        expect(at.y).toBeCloseTo(tile.center.y, 6);
        seen++;
      }
      expect(seen).toBeGreaterThan(100);
    });
  }
});

describe('HexNoiseAdapter', () => {
  const env = { size: { w: 200, h: 200 }, grid: { size: 16, orientation: 'pointy' } } as never;
  const state = {
    seed: 'seed',
    frequency: 0.15,
    offsetX: 0,
    offsetY: 0,
    intensity: 0.5,
    gamma: 1,
    min: 0,
    max: 1,
    mode: 'shape' as const,
  };
  const draw = (s: Parameters<NonNullable<typeof HexNoiseAdapter.drawMain>>[1]) => {
    const fills: string[] = [];
    const ctx = {
      beginPath() {},
      moveTo() {},
      lineTo() {},
      closePath() {},
      fill() {
        fills.push(String(this.fillStyle));
      },
      fillStyle: '',
    };
    HexNoiseAdapter.drawMain?.(ctx as never, s, env);
    return fills;
  };

  it('draws nothing without cells, and one hex per cell with them', () => {
    expect(draw(state)).toEqual([]);
    expect(
      draw({
        ...state,
        cells: { key: 'k', q: [0, 1, 2], r: [0, 0, 1], v: [0, 0.5, 1], grey: [0, 63, 127] },
      }),
    ).toEqual(['rgb(0,0,0)', 'rgb(63,63,63)', 'rgb(127,127,127)']);
  });
});
