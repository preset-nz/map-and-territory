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
  /** The cliff strokes, five numbers each: the thick end's middle, the thin end, the width. */
  hachures?: number[];
  /** A terrain edge's band: what is inside it, even-odd, is paper under the floor. */
  band?: CoastCurve[];
  /** A terrain edge's floor, which the grid and the hex names are kept to. */
  floor?: CoastFloor;
  /** The rows across a terrain edge's flooded floor. */
  flooded?: CoastCurve[];
  /** The single marks on the water outside its wall. */
  strays?: CoastCurve[];
}

/** The inner side of a wall, filled nonzero, and the hexes inside it (`Floor`, `coast.rs`). */
export interface CoastFloor {
  path: CoastCurve[];
  q: number[];
  r: number[];
  /** How far each hex's name moves from its usual place to clear the wall, in paper px. */
  dx: number[];
  dy: number[];
}

/** The layer kinds drawn from a `CoastShape`. */
export const EDGE_KINDS: ReadonlySet<string> = new Set(['coast', 'terrain-edge']);

export interface CoastState {
  /** Absent for a coast that draws nothing: its source is gone, or one above it is drawn. */
  shape?: CoastShape;
  /** A CSS colour for each of the shape's fills. */
  colours?: string[];
  ink?: string;
  /** The paper's colour, which a terrain edge's band is. */
  paper?: string;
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
/** A terrain edge's water marks, against its wall's width. */
const FLOODED = { width: 0.3, alpha: 0.85 };
const STRAYS = { width: 0.3, alpha: 0.6 };
/** The high-water line and the dashes, the same way. */
const TIDE = { width: 0.45, alpha: 0.8 };
const BROKEN = { width: 0.65, alpha: 0.75 };

export function trace(ctx: CanvasRenderingContext2D, curves: CoastCurve[]) {
  ctx.beginPath();
  for (const { closed, points: p } of curves) {
    ctx.moveTo(p[0]!, p[1]!);
    for (let i = 2; i + 5 < p.length; i += 6) {
      ctx.bezierCurveTo(p[i]!, p[i + 1]!, p[i + 2]!, p[i + 3]!, p[i + 4]!, p[i + 5]!);
    }
    if (closed) ctx.closePath();
  }
}

/** The cliff's strokes, each a wedge from its top down to a point, filled as one. */
function hachure(ctx: CanvasRenderingContext2D, strokes: number[]) {
  ctx.beginPath();
  for (let i = 0; i + 4 < strokes.length; i += 5) {
    const [x, y, toX, toY, width] = strokes.slice(i, i + 5) as [
      number,
      number,
      number,
      number,
      number,
    ];
    const long = Math.hypot(toX - x, toY - y) || 1;
    const dx = ((toX - x) / long) * width;
    const dy = ((toY - y) / long) * width;
    ctx.moveTo(x - dy / 2, y + dx / 2);
    ctx.lineTo(toX, toY);
    ctx.lineTo(x + dy / 2, y - dx / 2);
    ctx.closePath();
  }
  ctx.fill();
}

function strokeLine(
  ctx: CanvasRenderingContext2D,
  shape: CoastShape,
  ink = '#000000',
  lineOnly = false,
  ground?: RenderEnv['ground'],
) {
  ctx.save();
  ctx.strokeStyle = ink;
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  // the layer's opacity is already on the context
  const whole = ctx.globalAlpha;
  const fine = (
    to: CanvasRenderingContext2D,
    curves: CoastCurve[] | undefined,
    { width, alpha }: (typeof RIPPLES)[number],
    under = 1,
  ) => {
    if (!curves?.length) return;
    to.globalAlpha = under * alpha;
    to.lineWidth = shape.width * width;
    trace(to, curves);
    to.stroke();
  };
  const waves = (to: CanvasRenderingContext2D, under: number) => {
    to.strokeStyle = ink;
    to.lineJoin = 'round';
    to.lineCap = 'round';
    for (const [i, look] of RIPPLES.entries()) fine(to, shape.ripples?.[i], look, under);
    fine(to, shape.flooded, FLOODED, under);
    fine(to, shape.strays, STRAYS, under);
  };
  // the waves take the ink on dark over marked ground; the coast's own line keeps the ink
  if (ground) ground.tint(ctx, (to) => waves(to, 1));
  else waves(ctx, whole);
  fine(ctx, shape.tide, TIDE, whole);
  fine(ctx, shape.broken, BROKEN, whole);
  ctx.globalAlpha = whole;
  // under the coast line, which covers their thin ends
  // a terrain edge's go under its floor, with the fills; with no fills drawn, here
  if (shape.hachures && (!shape.band || lineOnly)) {
    ctx.fillStyle = ink;
    hachure(ctx, shape.hachures);
  }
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

export function drawFills(
  ctx: CanvasRenderingContext2D,
  state: CoastState,
  env: RenderEnv,
  /** Sets how one fill paints, in place of its colour; null is the band. For the ground mask. */
  paint?: (fill: number | null) => void,
) {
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
      if (paint) paint(c);
      else ctx.fillStyle = colour;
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
  if (shape.band) {
    trace(ctx, shape.band);
    if (paint) paint(null);
    else ctx.fillStyle = state.paper ?? '#ffffff';
    ctx.fill('evenodd');
    if (shape.hachures && !paint) {
      ctx.fillStyle = state.ink ?? '#000000';
      hachure(ctx, shape.hachures);
    }
  }
  within(shape.flats);
  within(shape.land);
}

export const CoastAdapter: LayerAdapter<CoastState> = {
  title: 'Coast',
  drawMain(ctx, state, env) {
    drawFills(ctx, state, env);
    if (state.shape) strokeLine(ctx, state.shape, state.ink, state.lineOnly, env.ground);
  },
  drawFills(ctx, state, env) {
    drawFills(ctx, state, env);
  },
  drawLine(ctx, state, env) {
    if (state.shape) strokeLine(ctx, state.shape, state.ink, state.lineOnly, env.ground);
  },
  getInvalidationKey(state) {
    const colours = state.colours?.join() ?? '';
    return `coast:${state.shape?.key ?? '-'}:${colours}:${state.ink}:${state.paper}:${state.lineOnly ? 1 : 0}:${state.opacity}`;
  },
};

export const CoastType = {
  id: 'coast',
  title: 'Coast',
  adapter: CoastAdapter,
  policy: { canDelete: true, canDuplicate: true },
} as const;

/** The terrain edge (epic 41): the same shape and drawing, with a band and a heavier line. */
export const TerrainEdgeType = {
  id: 'terrain-edge',
  title: 'Terrain Edge',
  adapter: { ...CoastAdapter, title: 'Terrain Edge' },
  policy: { canDelete: true, canDuplicate: true },
} as const;
