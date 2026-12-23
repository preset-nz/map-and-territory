// The canvas element is a fixed box at least as big as the view, so the browser never
// stretches the old picture while the window is resized (triage row 4).
import { describe, expect, it } from 'vitest';
import { bufferFor, sizeCanvas } from '@/app/canvas-buffer';

const screen = { w: 1800, h: 1169 };

describe('the canvas buffer', () => {
  it('starts at the screen and stays while the view fits in it', () => {
    const first = bufferFor(null, { w: 800, h: 600 }, screen);
    expect(first).toEqual(screen);
    expect(bufferFor(first, { w: 1700, h: 1100 }, screen)).toBe(first);
    expect(bufferFor(first, { w: 300, h: 200 }, screen)).toBe(first);
  });

  it('grows for a view bigger than it, and never shrinks', () => {
    const grown = bufferFor(screen, { w: 2000, h: 600 }, screen);
    expect(grown).toEqual({ w: 2000, h: 1169 });
    expect(bufferFor(grown, { w: 800, h: 600 }, { w: 1200, h: 800 })).toBe(grown);
  });

  it('sets the element to the bitmap at one device pixel each', () => {
    const canvas = document.createElement('canvas');
    sizeCanvas(canvas, { w: 1001, h: 601 }, 1.5);
    expect(Number.parseFloat(canvas.style.width)).toBeCloseTo(1501 / 1.5, 1);
    expect(Number.parseFloat(canvas.style.height)).toBeCloseTo(901 / 1.5, 1);
  });
});
