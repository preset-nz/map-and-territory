import { describe, expect, it } from 'vitest';
import { inkShift, lightness, shiftLightness } from '@/lib/oklab';

describe('inkShift', () => {
  it('keeps the asked shade where there is room', () => {
    expect(inkShift('#d8d8d8', -0.2)).toBe(-0.2);
    expect(inkShift('#8b0000', -0.2)).toBe(-0.2);
  });
  it('turns darker ink lighter on a near-black hex, so the marks show', () => {
    expect(inkShift('#0c0c0c', -0.2)).toBe(0.2);
    const ink = shiftLightness('#0c0c0c', inkShift('#0c0c0c', -0.2));
    expect(lightness(ink)).toBeGreaterThan(lightness('#0c0c0c') + 0.15);
  });
  it('turns lighter ink darker on a near-white hex', () => {
    expect(inkShift('#ffffff', 0.2)).toBe(-0.2);
  });
  it('leaves a zero shade alone', () => {
    expect(inkShift('#000000', 0)).toBe(0);
  });
});
