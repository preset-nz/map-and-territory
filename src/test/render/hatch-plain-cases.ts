// Hatch rasters with no coast, as inputs for the byte comparison in hatch-coast.test.ts.
import { createHash } from 'node:crypto';
import type * as Hatch from '@/layers/hatch-raster';
import type { HatchKernel } from '@/lib/hatch-kernel';

const style = (over: Partial<Hatch.RasterStyle>): Hatch.RasterStyle => ({
  pattern: 'lines',
  layers: 1,
  angle: 0,
  spacing: 0.2,
  weight: 1,
  pen: 1,
  crossSize: 1,
  crossAspect: 1,
  jitter: 0.3,
  seed: 1,
  tone: 0.35,
  ...over,
});

const STYLES = {
  a: style({}),
  b: style({ pattern: 'dashes', seed: 2 }),
  c: style({ pattern: 'stipple', seed: 3, tone: 0.4 }),
  d: style({ pattern: 'crosses', layers: 2, angle: 45, spacing: 0.28, seed: 4, tone: 0.55 }),
};

function cells(shift: number): Record<string, Hatch.RasterCell> {
  const out: Record<string, Hatch.RasterCell> = {};
  const ids = ['a', 'b', 'c', 'd'];
  for (let q = -6; q <= 6; q++) {
    for (let r = -4; r <= 4; r++) {
      if ((q * 7 + r * 3 + shift) % 5 === 0) continue;
      const id = ids[(Math.floor((q + 6) / 3) + Math.floor((r + 4) / 3)) % 4]!;
      out[`${q},${r}`] =
        (q + r) % 6 === 0 ? { terrainId: id, color: '#a04040' } : { terrainId: id };
    }
  }
  return out;
}

/** A hash of each case's bytes, built by `hatch`: whole rasters, then one brought up to date. */
export function plainHashes(
  hatch: Pick<typeof Hatch, 'buildRaster' | 'updateRaster'>,
  kernel: HatchKernel,
): Record<string, string> {
  const hash = (r: Hatch.Raster) => createHash('sha256').update(r.rgba).digest('hex').slice(0, 16);
  const out: Record<string, string> = {};
  for (const orientation of ['pointy', 'flat'] as const) {
    for (const variation of [0, 0.5]) {
      const input: Hatch.RasterInput = {
        cells: cells(0),
        styles: STYLES,
        fills: { a: '#6fa3c7', b: '#d8cf8c', c: '#5f8f56', d: '#8c8c93' },
        hexSize: 20,
        orientation,
        paper: { w: 320, h: 220 },
        scale: 1.5,
        inkShade: -0.2,
        density: 1,
        variation,
        shadeSeed: 77,
      };
      const name = `${orientation} ${variation}`;
      const raster = hatch.buildRaster(kernel, input);
      out[`${name} built`] = hash(raster);
      hatch.updateRaster(kernel, raster, input.cells, { ...input, cells: cells(1) });
      out[`${name} updated`] = hash(raster);
    }
  }
  return out;
}
