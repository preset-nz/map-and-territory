import { type CoastFloor, trace } from '@/layers/adapters/coast';
import { iconSize } from '@/layers/adapters/location-icon';
import { anchorOf, ICON_SIDE } from '@/layers/adapters/locations';
import { MUTED_INK_ALPHA } from '@/layers/adapters/title';
import {
  type Edge,
  type EdgeWobble,
  edgeHash,
  fitDashPattern,
  type HexOrientation,
  type LineStyle,
  misregistrationShift,
  noiseAlongEdge,
  noiseAtPoint,
  noisyWidth,
  ownedEdgeKeys,
  ownedEdges,
  seedBase,
  traceInkEdge,
  widthField,
  widthStep,
} from '@/layers/hex-lines';
import { hexTiles } from '@/layers/hex-utils';
import { applyInkMask, getInkMask, type InkParams, makeSurface } from '@/layers/ink-noise';
import type { LayerAdapter, RenderEnv } from '@/layers/types';
import { toPoint } from '@/lib/hex/layout';
import type { Axial } from '@/lib/hex/types';
import { faceFont } from '@/render/faces';

export type { HexOrientation };

export interface HexgridState {
  size: number; // hex radius in px
  orientation: HexOrientation; // 'pointy' | 'flat'
  color: string; // stroke color when not inheriting from palette
  usePaletteColor: boolean; // inherit color from active palette setting when true
  alpha: number;
  lineWidth: number; // paper px
  hairline: boolean; // the thinnest line the output draws: one device px, lineWidth ignored
  lineStyle: LineStyle;
  dashLength: number; // in line widths
  gapLength: number; // in line widths, the visible space between marks
  seed: string; // picks the misregistration direction and the corner jitter
  misregistration: number; // px the whole grid sits off the paper
  cornerJitter: number; // px, the most a corner moves
  widthNoise: number; // 0..1, how much the line swells and thins (solid lines only)
  noiseScale: number; // px, the length of one swell
  joinCorners: boolean; // edges meeting at a corner share its width
  inkNoise: number; // 0..1, how uneven the ink density is (all line styles)
  inkScale: number; // px, the size of one patch of ink
  origin?: { x: number; y: number }; // future use
  /** Every named hex, when the map prints names in them (epic 38); the frame's, never built here. */
  names?: HexNames;
  /** The map's face and the grid's ink, for the names; with `names` only. */
  face?: string;
  ink?: string;
  /** While the map has a terrain edge: where the lines and the names are kept to. */
  floor?: HexFloor;
  /** The icons standing on the map: a name one of them touches is left out. */
  icons?: HexIcons;
  /** While the map prints names on the border: what it says, and in what (epic 38). */
  border?: HexBorder;
}

/** A column's or a row's label, and where it stands along the two sides that carry it. */
export interface BorderLabel {
  text: string;
  near: number;
  far: number;
}

/** A map's border as Rust derives it (`coords.rs`): all in paper px. */
export interface BorderNames {
  /** How far in from each edge of the paper the neatline is. */
  neat: number;
  /** The letters' size. */
  size: number;
  /** Left to right: `near` along the top, `far` along the bottom. */
  columns: BorderLabel[];
  /** Top to bottom: `near` down the left, `far` down the right. */
  rows: BorderLabel[];
}

/** The border as the frame gathers it for the grid's state. */
export interface HexBorder extends BorderNames {
  /** The names' key: changes whenever a label can. */
  key: string;
  /** Where the strip starts: the trim, or the paper's edge. */
  inset: number;
  face: string;
  ink: string;
  paper: string;
}

/** The place icons over a map's grid, as the frame gathers them; with `names` only. */
export interface HexIcons {
  /** Changes whenever an icon's file, hexes or size does. */
  key: string;
  /** `unit` is the place's `markerUnit`, in paper px. */
  placed: { icon: string; hexes: Axial[]; unit: number }[];
}

/** The union of the floors of a map's terrain edges, as the frame gathers it (epic 41). */
export interface HexFloor extends CoastFloor {
  /** Changes whenever a floor can. */
  key: string;
}

/** A map's named hexes as Rust derives them (`coords.rs`): hex `i` is axial `(q[i], r[i])`. */
export interface HexNames {
  /** Changes whenever the names can. */
  key: string;
  q: number[];
  r: number[];
  name: string[];
  /** How far above its centre a name sits, as a share of the hex's radius. */
  anchor: number;
  /** The trim in from each edge of the paper, in paper px; 0 on a shape that isn't trimmed. */
  inset: number;
  border: BorderNames;
}

/** A name's letters against the hex's radius. */
const NAME_SIZE = 0.3;
/** Letters under this many device px are specks: the screen leaves every name out. */
const NAME_MIN_DEVICE_PX = 4;
/** The neatline's width in paper px. */
const NEATLINE = 1.5;
/** The least room between two border labels, against their size. */
const LABEL_GAP = 0.35;

// (removed unused pattern cache helper)

/** Edge lengths are grouped to this many px to share a dash pattern when corners are jittered. */
const LENGTH_BIN = 0.25;

let scratchCanvas: OffscreenCanvas | null = null;

/**
 * The ink-noise scratch, one per worker, as big as the view being drawn (`env.device`; the
 * canvas may be larger): it takes ctx's transform, so the paper lands on the same device pixels
 * in it as in ctx.
 */
function scratchFor(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  deviceScale: number,
  device?: { w: number; h: number },
): OffscreenCanvas | null {
  const cw = device?.w ?? (ctx.canvas?.width || Math.ceil(w * deviceScale));
  const ch = device?.h ?? (ctx.canvas?.height || Math.ceil(h * deviceScale));
  if (!scratchCanvas) scratchCanvas = makeSurface(cw, ch);
  else if (scratchCanvas.width !== cw || scratchCanvas.height !== ch) {
    scratchCanvas.width = cw;
    scratchCanvas.height = ch;
  }
  return scratchCanvas;
}

/** Where a name parts into two: letters from digits (C|4), or a number in half (03|04). */
function split(name: string): number {
  const digit = name.search(/\d/);
  return digit > 0 ? digit : name.length >> 1;
}

/**
 * Each hex's name in its top, in the map's face and the grid's ink, muted. Text to read, so it
 * doesn't fade with the grid's line strength, and it has its own path past the ink noise. The
 * screen sets only the names in view; an export sets them all. A name the paper's edge (the trim,
 * on a shape made to be trimmed) would cut is left out: half of "A5" reads as a different hex. So
 * is one the border would cut or cover.
 *
 * Each name is set as two pieces. Every hex's name differs, and WebKit shapes a few thousand
 * different strings afresh on each draw; the pieces repeat, so their shapes stay cached (6,500
 * names: 21 ms whole, 10 ms in pieces).
 */
function drawNames(
  ctx: CanvasRenderingContext2D,
  state: HexgridState,
  names: HexNames,
  env: RenderEnv,
  shift: { x: number; y: number },
) {
  const { size, orientation } = state;
  const px = size * NAME_SIZE;
  if (!env.exporting && px * (env.deviceScale || 1) < NAME_MIN_DEVICE_PX) return;
  // safe to cull: a camera move redraws from layer 0 (`prefixCache.ts`), so no cached bitmap
  // outlives the view it was drawn for
  const view = env.exporting ? undefined : env.visible;
  const layout = {
    size,
    orientation,
    origin: { x: env.size.w / 2 + shift.x, y: env.size.h / 2 + shift.y },
  };
  ctx.save();
  const full = ctx.globalAlpha;
  ctx.globalAlpha = full * MUTED_INK_ALPHA;
  ctx.fillStyle = state.ink ?? env.palette.grid.line;
  ctx.font = faceFont(state.face ?? 'condensed', px);
  ctx.textAlign = 'left';
  ctx.textBaseline = 'middle';
  const { floor } = state;
  // each floor hex, and how far its name moves to clear the wall
  const floored =
    floor && new Map(floor.q.map((q, i) => [`${q},${floor.r[i]}`, [floor.dx[i]!, floor.dy[i]!]]));
  // the icons don't shift with a misregistered grid
  const still = { ...layout, origin: { x: env.size.w / 2, y: env.size.h / 2 } };
  const boxes = (state.icons?.placed ?? []).flatMap(({ icon, hexes, unit }) => {
    const mask = env.icons?.get(icon);
    if (!mask) return [];
    const c = anchorOf(hexes, still);
    const { w, h } = iconSize(mask, unit * ICON_SIDE);
    return [{ x: c.x - w / 2, y: c.y - h / 2, w, h }];
  });
  const widths = new Map<string, number>();
  const widthOf = (piece: string) => {
    let width = widths.get(piece);
    if (width === undefined) {
      width = ctx.measureText(piece).width;
      widths.set(piece, width);
    }
    return width;
  };
  for (let i = 0; i < names.name.length; i++) {
    const moved = floored?.get(`${names.q[i]},${names.r[i]}`);
    if (floored && !moved) continue;
    const [dx, dy] = moved ?? [0, 0];
    const c = toPoint({ q: names.q[i]!, r: names.r[i]! }, layout);
    const y = c.y - names.anchor * size + dy!;
    // a name is narrower than the hex's radius either side of its middle
    if (
      view &&
      (c.x + size < view.x ||
        c.x - size > view.x + view.w ||
        y + px < view.y ||
        y - px > view.y + view.h)
    ) {
      continue;
    }
    const name = names.name[i]!;
    const at = split(name);
    const head = name.slice(0, at);
    const tail = name.slice(at);
    const headWidth = widthOf(head);
    const half = (headWidth + widthOf(tail)) / 2;
    const left = c.x + dx! - half;
    const inset = state.border?.neat ?? names.inset;
    if (
      left < inset ||
      left + half * 2 > env.size.w - inset ||
      y < inset + px / 2 ||
      y > env.size.h - inset - px / 2
    ) {
      continue;
    }
    // half a name beside a bed, or one between two stairs, reads as neither
    if (
      boxes.some(
        (b) =>
          left < b.x + b.w && left + half * 2 > b.x && y - px / 2 < b.y + b.h && y + px / 2 > b.y,
      )
    ) {
      continue;
    }
    // one name, one ink: that of most of the ground under it
    const dark = env.ground?.isDark(left, y - px / 2, half * 2, px);
    const own: string | CanvasGradient | CanvasPattern = ctx.fillStyle;
    if (dark) {
      ctx.fillStyle = env.ground!.ink;
      // muted light ink sinks into a dark ground
      ctx.globalAlpha = full;
    }
    ctx.fillText(head, left, y);
    ctx.fillText(tail, left + headWidth, y);
    ctx.fillStyle = own;
    if (dark) ctx.globalAlpha = full * MUTED_INK_ALPHA;
  }
  ctx.restore();
}

/**
 * Which of a side's labels to set so no two run together: every one, or every second, third and
 * so on from the first, as `extent` (the widest, or the letters' height) needs.
 */
export function labelStep(at: readonly number[], extent: number, gap: number): number {
  let pitch = Number.POSITIVE_INFINITY;
  for (let i = 1; i < at.length; i++) pitch = Math.min(pitch, Math.abs(at[i]! - at[i - 1]!));
  return Number.isFinite(pitch) && pitch > 0 ? Math.max(1, Math.ceil((extent + gap) / pitch)) : 1;
}

/**
 * The border: a strip of paper over the map's outer edge, a neatline round what is left, and
 * each column's and row's label in the strip. It is drawn over the map and moves nothing. The
 * strip starts at the trim; the paper runs on under the bleed, so a cut a little off shows no
 * ground. A label that would reach into a corner is left out.
 */
function drawBorder(ctx: CanvasRenderingContext2D, border: HexBorder, env: RenderEnv) {
  const { w, h } = env.size;
  const { neat, inset, size, columns, rows } = border;
  if (w <= neat * 2 || h <= neat * 2) return;
  ctx.save();
  ctx.fillStyle = border.paper;
  // one ring, not four strips: their shared edges would show the map through in hairlines
  ctx.beginPath();
  ctx.rect(0, 0, w, h);
  ctx.rect(neat, neat, w - neat * 2, h - neat * 2);
  ctx.fill('evenodd');
  ctx.strokeStyle = border.ink;
  ctx.lineWidth = NEATLINE;
  ctx.strokeRect(neat, neat, w - neat * 2, h - neat * 2);
  if (env.exporting || size * (env.deviceScale || 1) >= NAME_MIN_DEVICE_PX) {
    ctx.fillStyle = border.ink;
    ctx.font = faceFont(border.face, size);
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    const gap = size * LABEL_GAP;
    const middle = (inset + neat) / 2;
    const widths = columns.map((c) => ctx.measureText(c.text).width);
    const widest = Math.max(0, ...widths);
    for (const [side, y] of [
      ['near', middle],
      ['far', h - middle],
    ] as const) {
      const step = labelStep(
        columns.map((c) => c[side]),
        widest,
        gap,
      );
      columns.forEach((c, i) => {
        const x = c[side];
        const half = widths[i]! / 2;
        if (i % step === 0 && x - half >= neat && x + half <= w - neat) ctx.fillText(c.text, x, y);
      });
    }
    for (const [side, x] of [
      ['near', middle],
      ['far', w - middle],
    ] as const) {
      const step = labelStep(
        rows.map((r) => r[side]),
        size,
        gap,
      );
      rows.forEach((r, i) => {
        const y = r[side];
        if (i % step === 0 && y - size / 2 >= neat && y + size / 2 <= h - neat) {
          ctx.fillText(r.text, x, y);
        }
      });
    }
  }
  ctx.restore();
}

export const HexgridAdapter: LayerAdapter<HexgridState> = {
  title: 'Hex Grid',
  drawMain(ctx, state, env: RenderEnv) {
    const { w, h } = env.size;
    const { size, orientation, color, alpha, lineWidth, usePaletteColor } = state;
    const style = state.lineStyle;
    const r = size;
    const paletteStroke = env.palette.grid.line;
    const stroke = usePaletteColor
      ? paletteStroke
      : color && color.length > 0
        ? color
        : paletteStroke;
    const a = alpha;
    const deviceScale = env.deviceScale || 1;

    const inkNoise = Math.min(1, Math.max(0, state.inkNoise));
    // 1 px is 1 paper px on every display (epic 07 story 6). A hairline is one device pixel at
    // any zoom, fit and pixel ratio; its dashes keep the rhythm of a 1 paper px line.
    const hairline = state.hairline === true;
    const lineW = hairline ? 1 / deviceScale : Math.max(1, lineWidth);
    const dashWidth = hairline ? 1 : lineW;
    const styleCtx = (c: CanvasRenderingContext2D, alpha: number) => {
      c.globalAlpha = alpha;
      c.strokeStyle = stroke;
      c.lineWidth = lineW;
    };

    const tilingConfig = {
      size: r,
      orientation,
      center: { x: w / 2, y: h / 2 },
      bounds: { w, h },
      padding: 2,
    };

    // Every edge once, as its own subpath, in one stroke: a dash pattern restarts at each
    // subpath, and a shared edge drawn from both sides would put two phases on top of each
    // other. Round caps close the corners that closed hex paths used to join.
    const dash = state.dashLength;
    const gap = state.gapLength;
    const misregistration = Math.max(0, state.misregistration);
    const jitter = Math.max(0, state.cornerJitter);
    const seed = state.seed;
    const wobble: EdgeWobble | undefined =
      misregistration > 0 || jitter > 0
        ? {
            origin: tilingConfig.center,
            base: seedBase(seed),
            jitter,
            shift: misregistrationShift(seed, misregistration),
          }
        : undefined;

    // a hairline has no width to vary
    const widthNoise = hairline ? 0 : Math.min(1, Math.max(0, state.widthNoise));

    // The lines, in whatever ctx they go to: the layer's own, or the ink noise's scratch.
    const paintInk = (ctx: CanvasRenderingContext2D) => {
      ctx.lineCap = 'round';
      if (style === 'solid' && widthNoise > 0) {
        // Width varies along each edge, which a stroke can't do: each edge is a filled outline,
        // all in one path and one fill (nonzero, so overlaps at corners paint once).
        const scale = Math.max(1, state.noiseScale);
        const join = state.joinCorners;
        const field = widthField(
          seed,
          widthNoise,
          scale,
          join,
          wobble?.shift ?? { x: 0, y: 0 },
          tilingConfig.center,
        );
        const step = widthStep(scale);
        const w0 = ctx.lineWidth;
        ctx.fillStyle = stroke;
        ctx.beginPath();
        for (const tile of hexTiles(tilingConfig)) {
          const edges = ownedEdges(tile.center, r, orientation, wobble);
          const keys = join
            ? undefined
            : ownedEdgeKeys(tile.center, r, orientation, tilingConfig.center);
          edges.forEach(([a, b], i) => {
            const offset = keys ? edgeHash(field.edgeBase, keys[i]![0], keys[i]![1]) * 200 : 0;
            traceInkEdge(ctx, a, b, step, (s, x, y) =>
              noisyWidth(
                w0,
                widthNoise,
                join ? noiseAtPoint(field, x, y) : noiseAlongEdge(field, s, offset),
              ),
            );
          });
        }
        ctx.fill();
      } else if (style === 'solid' || jitter === 0) {
        // all edges are r long (the shift moves them together), so one pattern fits them all
        const plan = fitDashPattern(style, dash, gap, dashWidth, r);
        ctx.setLineDash(plan.pattern);
        ctx.lineDashOffset = plan.offset;
        ctx.beginPath();
        for (const tile of hexTiles(tilingConfig)) {
          for (const [a, b] of ownedEdges(tile.center, r, orientation, wobble)) {
            ctx.moveTo(a.x, a.y);
            ctx.lineTo(b.x, b.y);
          }
        }
        ctx.stroke();
      } else {
        // Jittered edges differ in length and each needs its own fit, but a canvas stroke has
        // one dash pattern. Group edges by length to LENGTH_BIN and fit the group's length: a
        // few dozen strokes, not one per edge, and a corner is at most half a bin off the
        // pattern's end.
        const groups = new Map<number, Edge[]>();
        for (const tile of hexTiles(tilingConfig)) {
          for (const e of ownedEdges(tile.center, r, orientation, wobble)) {
            const bin = Math.round(Math.hypot(e[1].x - e[0].x, e[1].y - e[0].y) / LENGTH_BIN);
            const list = groups.get(bin);
            if (list) list.push(e);
            else groups.set(bin, [e]);
          }
        }
        for (const [bin, edges] of groups) {
          const plan = fitDashPattern(style, dash, gap, dashWidth, bin * LENGTH_BIN);
          ctx.setLineDash(plan.pattern);
          ctx.lineDashOffset = plan.offset;
          ctx.beginPath();
          for (const [a, b] of edges) {
            ctx.moveTo(a.x, a.y);
            ctx.lineTo(b.x, b.y);
          }
          ctx.stroke();
        }
      }
    };

    const inkScale = Math.max(1, state.inkScale);
    const ink: InkParams = {
      seed,
      amount: inkNoise,
      scale: inkScale,
      size: { w, h },
      origin: tilingConfig.center,
      shift: wobble?.shift ?? { x: 0, y: 0 },
    };
    // Ink noise: draw the lines whole into a scratch canvas, take the density mask's alpha
    // off them there, then lay the scratch on ctx once, at the layer's alpha. No canvas
    // (a test runner) or no 2D context: draw the lines plain.
    const mask = inkNoise > 0 ? getInkMask(ink) : null;
    const scratch = mask ? scratchFor(ctx, w, h, deviceScale, env.device) : null;
    const sctx = scratch?.getContext('2d') as CanvasRenderingContext2D | null | undefined;
    const lines = (ctx: CanvasRenderingContext2D) => {
      if (mask && scratch && sctx) {
        sctx.setTransform(1, 0, 0, 1, 0, 0);
        sctx.clearRect(0, 0, scratch.width, scratch.height);
        // the same transform as ctx's: the camera, the fit and the pixel ratio
        if (ctx.getTransform) sctx.setTransform(ctx.getTransform());
        else sctx.setTransform(deviceScale, 0, 0, deviceScale, 0, 0);
        sctx.save();
        styleCtx(sctx, 1);
        paintInk(sctx);
        sctx.restore();
        applyInkMask(sctx, mask, ink);
        ctx.save();
        ctx.setTransform(1, 0, 0, 1, 0, 0); // the scratch is in device pixels
        ctx.globalAlpha = a;
        ctx.drawImage(scratch as CanvasImageSource, 0, 0);
        ctx.restore();
      } else {
        ctx.save();
        styleCtx(ctx, a);
        paintInk(ctx);
        ctx.restore();
      }
    };
    const inked = () => {
      if (env.ground) env.ground.tint(ctx, lines);
      else lines(ctx);
    };
    if (state.floor) {
      // the smooth line, not hex steps; nonzero, so floors that overlap are both kept
      ctx.save();
      trace(ctx, state.floor.path);
      ctx.clip('nonzero');
      inked();
      ctx.restore();
    } else inked();
    // after the lines and outside the ink noise's scratch, shifted with the lines but not
    // jittered with their corners
    if (state.names) drawNames(ctx, state, state.names, env, wobble?.shift ?? { x: 0, y: 0 });
  },
  // above every other layer's drawing, and under the places, which stay in sight
  drawOverGrid(ctx, state, env) {
    if (state.border) drawBorder(ctx, state.border, env);
  },
  getInvalidationKey(state) {
    const s = state;
    const colorKey = s.usePaletteColor ? 'palette' : s.color;
    const names = s.names ? `:${s.names.key}:${s.face}:${s.ink}` : '';
    const floor = s.floor ? `:floor:${s.floor.key}` : '';
    const icons = s.icons ? `:icons:${s.icons.key}` : '';
    const b = s.border;
    const border = b ? `:border:${b.key}:${b.face}:${b.ink}:${b.paper}` : '';
    return `hexgrid:${s.size}:${s.orientation}:${colorKey}:${s.alpha}:${s.lineWidth}:${s.hairline}:${s.lineStyle}:${s.dashLength}:${s.gapLength}:${s.seed}:${s.misregistration}:${s.cornerJitter}:${s.widthNoise}:${s.noiseScale}:${s.joinCorners}:${s.inkNoise}:${s.inkScale}${names}${floor}${icons}${border}`;
  },
};

export const HexgridType = {
  id: 'hexgrid',
  title: 'Hex Grid',
  adapter: HexgridAdapter,
  policy: { canDelete: false, canDuplicate: false, maxInstances: 1 },
} as const;
