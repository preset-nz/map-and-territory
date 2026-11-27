// Epic 35 story 3b: the wasm kernel through its loader. The crate's own tests hold the maths
// (packages/modifiers); these hold the ABI the worker uses.
import { beforeAll, describe, expect, it } from 'vitest';
import { type HatchKernel, type KernelParams, PATTERN_CODES } from '@/lib/hatch-kernel';
import { testKernel } from './hatch-wasm';

const base: KernelParams = {
  pattern: 'lines',
  layers: 1,
  spacing: 6,
  angle: 30,
  weight: 1,
  pen: 1,
  crossSize: 1,
  crossAspect: 1,
  jitter: 0,
  seed: 7,
};

let kernel: HatchKernel;
beforeAll(async () => {
  kernel = await testKernel();
});

describe('the hatch kernel', () => {
  it('pins the pattern codes the crate reads', () => {
    expect(PATTERN_CODES).toEqual({ lines: 0, dashes: 1, crosses: 2, stipple: 3 });
  });

  it('gives coverage for full-tone lines and none for no tone', () => {
    const [w, h] = [60, 40];
    const frame = { origin: [0, 0] as [number, number], scale: 1 };
    const full = kernel.run(new Float32Array(w * h).fill(1), w, h, base, frame);
    expect(full.length).toBe(w * h);
    expect(Math.max(...full)).toBeGreaterThan(0.5);
    expect(Math.min(...full)).toBeGreaterThanOrEqual(0);
    expect(Math.max(...full)).toBeLessThanOrEqual(1);
    const none = kernel.run(new Float32Array(w * h), w, h, base, frame);
    expect(Math.max(...none)).toBe(0);
  });

  it('returns mark ids only when asked: none where nothing inks, never 0 where something does', () => {
    const [w, h] = [80, 60];
    const frame = { origin: [0, 0] as [number, number], scale: 1 };
    const tone = new Float32Array(w * h).fill(0.6);
    expect(kernel.runMarked(tone, w, h, base, frame, false).marks).toBeNull();
    for (const pattern of ['lines', 'dashes', 'crosses', 'stipple'] as const) {
      const p = { ...base, pattern, spacing: 8 };
      const a = kernel.runMarked(tone, w, h, p, frame, true);
      expect(a.marks).not.toBeNull();
      const marks = a.marks as Uint32Array;
      let inked = 0;
      for (let i = 0; i < w * h; i++) {
        if (a.coverage[i] > 0) {
          inked++;
          expect(marks[i], pattern).not.toBe(0);
        }
      }
      expect(inked, pattern).toBeGreaterThan(0);
      // asking for marks does not change the coverage
      expect(
        Buffer.from(kernel.run(tone, w, h, p, frame).buffer).equals(Buffer.from(a.coverage.buffer)),
      ).toBe(true);
    }
  });

  it('draws every pattern, crosses with two layers in f64 included', () => {
    const [w, h] = [80, 60];
    const tone = new Float32Array(w * h).fill(0.6);
    const frame = { origin: [0, 0] as [number, number], scale: 1 };
    for (const [pattern, layers] of [
      ['lines', 2],
      ['dashes', 1],
      ['crosses', 2],
      ['stipple', 1],
    ] as const) {
      const cov = kernel.run(tone, w, h, { ...base, pattern, layers, spacing: 8 }, frame);
      expect(Math.max(...cov), pattern).toBeGreaterThan(0);
    }
  });

  it('hatches a crop with its own frame as the same pixels of the full render', () => {
    const [w, h] = [160, 120];
    const tone = new Float32Array(w * h).map(
      (_, i) => 0.5 + 0.4 * Math.sin((i % w) * 0.13) * Math.cos(Math.floor(i / w) * 0.11),
    );
    const [cx, cy, cw, ch] = [50, 40, 60, 40];
    for (const scale of [1, 2]) {
      for (const pattern of ['lines', 'dashes', 'crosses', 'stipple'] as const) {
        const p = { ...base, pattern, layers: 2, spacing: 5 };
        const m = kernel.toneMargin(p, scale);
        const [x0, y0] = [cx - m, cy - m];
        const [pw, ph] = [cw + 2 * m, ch + 2 * m];
        const crop = new Float32Array(pw * ph);
        for (let y = 0; y < ph; y++) {
          crop.set(tone.subarray((y0 + y) * w + x0, (y0 + y) * w + x0 + pw), y * pw);
        }
        const full = kernel.run(tone, w, h, p, { origin: [0, 0], scale });
        const part = kernel.run(crop, pw, ph, p, { origin: [x0 / scale, y0 / scale], scale });
        let diff = 0;
        for (let y = 0; y < ch; y++) {
          for (let x = 0; x < cw; x++) {
            if (full[(cy + y) * w + cx + x] !== part[(y + m) * pw + x + m]) diff++;
          }
        }
        expect(diff, `${pattern} at ${scale}`).toBe(0);
      }
    }
  });

  it('has no margin for lines and dashes and some for the cell patterns', () => {
    expect(kernel.toneMargin({ ...base, pattern: 'lines' }, 1)).toBe(0);
    expect(kernel.toneMargin({ ...base, pattern: 'dashes' }, 1)).toBe(0);
    expect(kernel.toneMargin({ ...base, pattern: 'stipple' }, 1)).toBeGreaterThan(0);
    expect(kernel.toneMargin({ ...base, pattern: 'crosses' }, 2)).toBeGreaterThan(
      kernel.toneMargin({ ...base, pattern: 'crosses' }, 1),
    );
  });

  it('survives many calls and growing sizes (scratch buffers are reused and grown)', () => {
    const frame = { origin: [0, 0] as [number, number], scale: 1 };
    let last: Float32Array | null = null;
    for (const n of [10, 40, 20, 300, 30]) {
      const cov = kernel.run(new Float32Array(n * n).fill(1), n, n, base, frame);
      expect(cov.length).toBe(n * n);
      if (n === 30 && last) expect(cov[0]).toBeDefined();
      last = cov;
    }
  });
});
