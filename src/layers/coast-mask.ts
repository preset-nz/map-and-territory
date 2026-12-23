// How much of each raster pixel lies inside a coast's clip path, filled even-odd, as the coast
// layer clips its own fills. Canvas-free and deterministic: a pixel's value depends on the path,
// the scale and where the pixel is on the paper, never on which rect was asked for, so a part
// re-computed after an edit is the same bytes as the same part of the whole.

/** A closed line of cubic curves in paper px: `x, y`, then six numbers a curve (`coast.rs`). */
export interface MaskCurve {
  points: number[];
}

/** Sample rows per pixel row; along a row coverage is exact. */
const SUB = 4;
/** The longest straight piece a curve is cut into, in raster px, and the most pieces a curve. */
const PIECE = 3;
const PIECES = 24;

/** The path's straight edges at one scale: `x0, y0, x1, y1` each, in raster px. */
const flattened = new WeakMap<MaskCurve[], { scale: number; edges: Float64Array }>();

function edgesOf(curves: MaskCurve[], scale: number): Float64Array {
  const known = flattened.get(curves);
  if (known && known.scale === scale) return known.edges;
  const out: number[] = [];
  for (const { points: p } of curves) {
    let x = p[0]! * scale;
    let y = p[1]! * scale;
    const [sx, sy] = [x, y];
    for (let i = 2; i + 5 < p.length; i += 6) {
      const [ax, ay] = [x, y];
      const [bx, by, cx, cy] = [
        p[i]! * scale,
        p[i + 1]! * scale,
        p[i + 2]! * scale,
        p[i + 3]! * scale,
      ];
      const [dx, dy] = [p[i + 4]! * scale, p[i + 5]! * scale];
      const length =
        Math.hypot(bx - ax, by - ay) + Math.hypot(cx - bx, cy - by) + Math.hypot(dx - cx, dy - cy);
      const n = Math.min(PIECES, Math.max(1, Math.ceil(length / PIECE)));
      for (let k = 1; k <= n; k++) {
        const t = k / n;
        const u = 1 - t;
        const [wa, wb, wc, wd] = [u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t];
        const nx = wa * ax + wb * bx + wc * cx + wd * dx;
        const ny = wa * ay + wb * by + wc * cy + wd * dy;
        out.push(x, y, nx, ny);
        x = nx;
        y = ny;
      }
    }
    if (x !== sx || y !== sy) out.push(x, y, sx, sy);
  }
  const edges = Float64Array.from(out);
  flattened.set(curves, { scale, edges });
  return edges;
}

/** The coverage, 0 to 255, of each pixel of `rect` (raster px of the paper at `scale`). */
export function coverageMask(
  curves: MaskCurve[],
  scale: number,
  rect: { x: number; y: number; w: number; h: number },
): Uint8Array {
  const { x: left, y: top, w, h } = rect;
  const out = new Uint8Array(w * h);
  if (curves.length === 0) return out;
  const edges = edgesOf(curves, scale);
  // where each sample row crosses the path
  const rows: number[][] = Array.from({ length: h * SUB }, () => []);
  const first = top * SUB;
  for (let i = 0; i < edges.length; i += 4) {
    const x0 = edges[i]!;
    const y0 = edges[i + 1]!;
    const x1 = edges[i + 2]!;
    const y1 = edges[i + 3]!;
    // sample row j is at y = (j + 0.5) / SUB; an edge holds its lower end and not its upper
    const from = Math.max(first, Math.ceil(Math.min(y0, y1) * SUB - 0.5));
    const to = Math.min(first + h * SUB, Math.ceil(Math.max(y0, y1) * SUB - 0.5));
    for (let j = from; j < to; j++) {
      const y = (j + 0.5) / SUB;
      rows[j - first]!.push(x0 + ((x1 - x0) * (y - y0)) / (y1 - y0));
    }
  }
  // a row's values change only in the pixels a crossing lands in or beside: `part` and `step`
  // hold those, and the runs between them are filled whole
  const part = new Float64Array(w + 1);
  const step = new Int32Array(w + 1);
  const seen = new Uint8Array(w + 1);
  const touched: number[] = [];
  const touch = (i: number) => {
    if (seen[i]) return;
    seen[i] = 1;
    touched.push(i);
  };
  const right = left + w;
  const value = (samples: number) => Math.round((samples / SUB) * 255);
  for (let row = 0; row < h; row++) {
    for (let s = 0; s < SUB; s++) {
      const xs = rows[row * SUB + s]!;
      if (xs.length > 2) xs.sort((a, b) => a - b);
      else if (xs.length === 2 && xs[0]! > xs[1]!) xs.reverse();
      for (let k = 0; k + 1 < xs.length; k += 2) {
        const a = Math.max(left, xs[k]!);
        const b = Math.min(right, xs[k + 1]!);
        if (b <= a) continue;
        const i = Math.floor(a);
        const j = Math.floor(b);
        touch(i - left);
        if (i === j) {
          part[i - left]! += b - a;
          continue;
        }
        part[i - left]! += i + 1 - a;
        touch(i + 1 - left);
        step[i + 1 - left]!++;
        touch(j - left);
        step[j - left]!--;
        part[j - left]! += b - j;
      }
    }
    if (touched.length === 0) continue;
    touched.sort((a, b) => a - b);
    const at = row * w;
    let whole = 0;
    let from = 0;
    for (const t of touched) {
      if (t >= w) break;
      if (whole > 0 && t > from) out.fill(value(whole), at + from, at + t);
      whole += step[t]!;
      out[at + t] = value(whole + part[t]!);
      from = t + 1;
    }
    if (whole > 0 && from < w) out.fill(value(whole), at + from, at + w);
    for (const t of touched) {
      part[t] = 0;
      step[t] = 0;
      seen[t] = 0;
    }
    touched.length = 0;
  }
  return out;
}
