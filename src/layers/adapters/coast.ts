import { traceHexPath } from '@/layers/adapters/freeform-hex';
import type { LayerAdapter, RenderEnv } from '@/layers/types';
import { toPoint } from '@/lib/hex/layout';

/** A line of cubic curves in paper px (`Curve`, `coast.rs`). */
export interface CoastCurve {
  closed: boolean;
  /** `x, y`, then `c1x, c1y, c2x, c2y, x, y` for each curve. */
  points: number[];
}

/** One region: its hexes as parallel arrays, `fill[i]` indexing the colours, and its clip. */
export interface CoastRegion {
  q: number[];
  r: number[];
  fill: number[];
  path: CoastCurve[];
}

/** What Rust derived for one coast layer (`Coast`, `coast.rs`). */
export interface CoastShape {
  key: string;
  source: string;
  fills: { terrainId: string; color?: number[] }[];
  sea: CoastRegion;
  flats: CoastRegion;
  land: CoastRegion;
  line: CoastCurve[];
  again: CoastCurve[];
  width: number;
  /** The lines out to sea, the nearest first; absent with `waves` at none. */
  ripples?: CoastCurve[][];
  /** The high-water line, where flats part it from the coast line. */
  tide?: CoastCurve[];
  /** The wet sand's dashes. */
  broken?: CoastCurve[];
}

export interface CoastState {
  /** Absent for a coast that draws nothing: its source is gone, or one above it is drawn. */
  shape?: CoastShape;
  /** A CSS colour for each of the shape's fills. */
  colours?: string[];
  ink?: string;
  /** The source is filled with an image, which stays: only the line is drawn. */
  lineOnly?: boolean;
  opacity?: number;
}

/** The second stroke of a scratched line, as a share of the first's width. */
const AGAIN = 0.55;
/** Each ripple, nearest the coast first: its width as a share of the coast line's, and how
 * strongly it shows. */
const RIPPLES = [
  { width: 0.65, alpha: 0.75 },
  { width: 0.55, alpha: 0.55 },
  { width: 0.5, alpha: 0.38 },
  { width: 0.45, alpha: 0.24 },
];
/** The high-water line and the dashes, the same way. */
const TIDE = { width: 0.45, alpha: 0.8 };
const BROKEN = { width: 0.65, alpha: 0.75 };

function trace(ctx: CanvasRenderingContext2D, curves: CoastCurve[]) {
  ctx.beginPath();
  for (const { closed, points: p } of curves) {
    ctx.moveTo(p[0]!, p[1]!);
    for (let i = 2; i + 5 < p.length; i += 6) {
      ctx.bezierCurveTo(p[i]!, p[i + 1]!, p[i + 2]!, p[i + 3]!, p[i + 4]!, p[i + 5]!);
    }
    if (closed) ctx.closePath();
  }
}

function strokeLine(ctx: CanvasRenderingContext2D, shape: CoastShape, ink = '#000000') {
  ctx.save();
  ctx.strokeStyle = ink;
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  // the layer's opacity is already on the context
  const whole = ctx.globalAlpha;
  const fine = (curves: CoastCurve[] | undefined, { width, alpha }: (typeof RIPPLES)[number]) => {
    if (!curves?.length) return;
    ctx.globalAlpha = whole * alpha;
    ctx.lineWidth = shape.width * width;
    trace(ctx, curves);
    ctx.stroke();
  };
  for (const [i, look] of RIPPLES.entries()) fine(shape.ripples?.[i], look);
  fine(shape.tide, TIDE);
  fine(shape.broken, BROKEN);
  ctx.globalAlpha = whole;
  ctx.lineWidth = shape.width;
  trace(ctx, shape.line);
  ctx.stroke();
  if (shape.again.length > 0) {
    ctx.lineWidth = shape.width * AGAIN;
    trace(ctx, shape.again);
    ctx.stroke();
  }
  ctx.restore();
}

function drawFills(ctx: CanvasRenderingContext2D, state: CoastState, env: RenderEnv) {
  const { shape, colours = [] } = state;
  if (!shape || state.lineOnly) return;
  const { size, orientation } = env.grid;
  const layout = { size, orientation, origin: { x: env.size.w / 2, y: env.size.h / 2 } };
  // one path for each colour, so hexes of one colour meet with no seam
  const fill = (region: CoastRegion) => {
    colours.forEach((colour, c) => {
      ctx.beginPath();
      region.fill.forEach((f, i) => {
        if (f !== c) return;
        traceHexPath(ctx, toPoint({ q: region.q[i]!, r: region.r[i]! }, layout), layout);
      });
      ctx.fillStyle = colour;
      ctx.fill();
    });
  };
  const within = (region: CoastRegion) => {
    if (region.q.length === 0) return;
    ctx.save();
    trace(ctx, region.path);
    ctx.clip('evenodd');
    fill(region);
    ctx.restore();
  };
  fill(shape.sea);
  within(shape.flats);
  within(shape.land);
}

export const CoastAdapter: LayerAdapter<CoastState> = {
  title: 'Coast',
  drawMain(ctx, state, env) {
    drawFills(ctx, state, env);
    if (state.shape) strokeLine(ctx, state.shape, state.ink);
  },
  drawFills,
  drawLine(ctx, state) {
    if (state.shape) strokeLine(ctx, state.shape, state.ink);
  },
  getInvalidationKey(state) {
    const colours = state.colours?.join() ?? '';
    return `coast:${state.shape?.key ?? '-'}:${colours}:${state.ink}:${state.lineOnly ? 1 : 0}:${state.opacity}`;
  },
};

export const CoastType = {
  id: 'coast',
  title: 'Coast',
  adapter: CoastAdapter,
  policy: { canDelete: true, canDuplicate: true },
} as const;
