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

  it('keeps at least twice the trim on a paper that has one', () => {
    const trimmed = { ...paper, trim: 16 };
    expect(placeBox('top-left', 24, box, trimmed)).toEqual({ x: 32, y: 32 });
    expect(placeBox('top-left', 80, box, trimmed)).toEqual({ x: 80, y: 80 });
    expect(placeBox('top-centre', 0, box, trimmed).y).toBe(32);
  });
});
