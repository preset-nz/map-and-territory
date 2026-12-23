import { describe, expect, it } from 'vitest';
import { type Anchor, placeBox } from '@/render/furniture';

const paper = { w: 1000, h: 600 };
const box = { w: 200, h: 100 };

describe('placing furniture', () => {
  it('puts the box at its anchor, inset from the paper’s edges', () => {
    const at: [Anchor, number, number][] = [
      ['top-left', 24, 24],
      ['top-centre', 400, 24],
      ['top-right', 776, 24],
      ['bottom-left', 24, 476],
      ['bottom-centre', 400, 476],
      ['bottom-right', 776, 476],
    ];
    for (const [anchor, x, y] of at) expect(placeBox(anchor, 24, box, paper)).toEqual({ x, y });
  });

  it('reads a negative inset as none', () => {
    expect(placeBox('bottom-right', -5, box, paper)).toEqual({ x: 800, y: 500 });
  });
});
