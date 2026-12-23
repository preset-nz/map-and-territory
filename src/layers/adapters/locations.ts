// Locations (epic 28, first slice): each place's marker on its hex and its name beside it, in
// the grid's ink, plain or over a glow or label of the paper's colour (`labelStyle`). The frame
// projection resolves numbers, the face, the ink and the paper; the adapter draws what it is
// given. Hidden places draw faint with a dashed ring (the window only, until player copies).
// A place on more than one hex is an area: a tint over its hexes inside a dashed edge, with
// its marker and name at their middle. The layer draws in two passes: `drawMain` the
// areas at its place in the stack, `drawOverGrid` the markers and names after the grid, so no
// grid line or tint crosses a name. A place with an icon (epic 39) has it for its marker, in
// the same ink (`location-icon.ts`); in a layer left out of the key (epic 41) its closed
// insides are filled with paper first, so no grid line shows through the drawing.
import { drawIcon, iconSize, insidesOf } from '@/layers/adapters/location-icon';
import type { LayerAdapter, RenderEnv } from '@/layers/types';
import { corners, fromPoint, toPoint } from '@/lib/hex/layout';
import type { Axial, Layout, Point } from '@/lib/hex/types';
import { faceCaps, faceFont } from '@/render/faces';
import { textWidth } from '@/render/measure';

export type LocationMarker = 'number' | 'dot' | 'none';
/** How a name sits on the map: plain ink, outlined, a glow of paper behind it, or on a label. */
export type LabelStyle = 'plain' | 'outline' | 'glow' | 'label';

/** One place, as the projection gives it. */
export interface PlacedLocation {
  id: string;
  name: string;
  note?: string;
  hexes: { q: number; r: number }[];
  /** Its number in the map's key; null when its layer isn't numbered. */
  number: number | null;
  marker: LocationMarker;
  hidden: boolean;
  /** Its marker and name against the layer's size. */
  size: number;
  /** Its own drawing's path as written; the mask arrives through `env.icons`. */
  icon?: string;
}

export interface LocationsState {
  locations: PlacedLocation[];
  showLabels: boolean;
  /** False for a layer left out of the key: its icons' insides are filled with paper. */
  listed?: boolean;
  labelStyle: LabelStyle;
  /** How big markers and names are against the hex. */
  size: number;
  /** `map` is resolved by the projection, so the adapter sees a face id. */
  face: string;
  ink: string;
  paper: string;
  /** The paper's trim in paper px, on the shapes made to be trimmed. */
  trim?: number;
}

/** Sizes as fractions of the hex size, so the markers grow with the grid. */
const RING = 0.42;
const DOT = 0.16;
const NUMBER_SIZE = 0.42;
const NAME_SIZE = 0.5;
const NOTE_SIZE = 0.36;
/** The glow's blur, and the label's padding, as fractions of the hex size. */
const GLOW = 0.35;
const PAD = 0.12;
/** The outline's width either side of a letter, as a fraction of the hex size. */
const OUTLINE = 0.12;
/** How many times the glow is laid down. */
const GLOW_PASSES = 3;
/** A label's height against its letters' size. */
const LABEL_HEIGHT = 1.2;
/** A ring's line, a lone dot's ring and an area's edge, as fractions of the size they mark. */
const RING_LINE = 0.06;
const DOT_RING_LINE = 0.05;
const AREA_LINE = 0.06;
/** Dash and gap, as fractions of the size: a hidden place's ring, and an area's edge. */
const HIDDEN_DASH = [0.12, 0.08] as const;
const AREA_DASH = [0.2, 0.14] as const;
/** The gap from a marker to the name beside it, as a fraction of the size. */
const NAME_GAP = 0.15;
/** Where lines sit, in name sizes: an area's name under its marker, and a name and its note
 * either side of where the name alone would be. */
const UNDER_MARKER = 0.7;
const NAME_RISE = 0.4;
const NOTE_DROP = 0.55;
/** An icon's long side, as a fraction of the size. */
export const ICON_SIDE = 0.9;
/** The room between a hidden place's icon and its ring. */
const ICON_RING_PAD = 0.04;
/** A missing file's box: its line, and its file name's centre under it. */
const MISSING_LINE = 0.04;
const MISSING_DROP = 0.27;
/** An area's tint, as a strength of the ink. */
export const AREA_TINT = 0.1;
/** How faint a hidden place draws. */
export const HIDDEN_ALPHA = 0.45;

/** A marker's size from its place: the hex, the layer's size and the place's own. */
export const markerUnit = (hex: number, layer: number, place: number) => hex * layer * place;

function layoutOf(env: RenderEnv): Layout {
  const { size, orientation } = env.grid;
  return { size, orientation, origin: { x: env.size.w / 2, y: env.size.h / 2 } };
}

/**
 * A name of `px` letters in the layer's style: plain ink; outlined in the paper's colour; over
 * a glow of it, laid down a few times so it carries over dark ground; or on a paper label.
 */
function styledText(
  ctx: CanvasRenderingContext2D,
  text: string,
  x: number,
  y: number,
  px: number,
  style: LabelStyle,
  s: number,
  paper: string,
  ink: string,
) {
  if (style === 'outline') {
    ctx.strokeStyle = paper;
    ctx.lineWidth = s * OUTLINE * 2;
    ctx.lineJoin = 'round';
    ctx.strokeText(text, x, y);
  } else if (style === 'label') {
    const w = textWidth(ctx, text);
    // the letters' size, not the font string's leading weight, sets the label's height
    const h = px;
    const before = { center: w / 2, right: w }[ctx.textAlign as string] ?? 0;
    const left = x - before;
    ctx.fillStyle = paper;
    const box = h * LABEL_HEIGHT;
    ctx.fillRect(left - s * PAD, y - box / 2, w + s * PAD * 2, box);
  } else if (style === 'glow') {
    ctx.save();
    ctx.shadowColor = paper;
    ctx.shadowBlur = s * GLOW;
    ctx.fillStyle = paper;
    for (let i = 0; i < GLOW_PASSES; i++) ctx.fillText(text, x, y);
    ctx.restore();
  }
  ctx.fillStyle = ink;
  ctx.fillText(text, x, y);
}

/**
 * The edges round the outside of `hexes`: each hex side whose neighbour across it is not in
 * the set, as corner pairs. The neighbour is the hex centre mirrored through the side's
 * middle, so it holds for pointy and flat grids alike.
 */
export function areaEdges(hexes: readonly Axial[], layout: Layout): [Point, Point][] {
  const inside = new Set(hexes.map((h) => `${h.q},${h.r}`));
  const edges: [Point, Point][] = [];
  for (const h of hexes) {
    const c = toPoint(h, layout);
    const pts = corners(c, layout);
    for (let i = 0; i < 6; i++) {
      const a = pts[i];
      const b = pts[(i + 1) % 6];
      const n = fromPoint({ x: a.x + b.x - c.x, y: a.y + b.y - c.y }, layout);
      if (!inside.has(`${n.q},${n.r}`)) edges.push([a, b]);
    }
  }
  return edges;
}

/** An area's tint over its hexes, in one path so the seams don't show, and its dashed edge. */
function drawArea(
  ctx: CanvasRenderingContext2D,
  hexes: readonly Axial[],
  layout: Layout,
  ink: string,
) {
  const s = layout.size;
  ctx.save();
  ctx.beginPath();
  for (const h of hexes) {
    const pts = corners(toPoint(h, layout), layout);
    ctx.moveTo(pts[0].x, pts[0].y);
    for (const p of pts.slice(1)) ctx.lineTo(p.x, p.y);
    ctx.closePath();
  }
  ctx.globalAlpha *= AREA_TINT;
  ctx.fillStyle = ink;
  ctx.fill();
  ctx.restore();
  ctx.beginPath();
  for (const [a, b] of areaEdges(hexes, layout)) {
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
  }
  ctx.strokeStyle = ink;
  ctx.lineWidth = Math.max(1, s * AREA_LINE);
  ctx.lineCap = 'round';
  ctx.setLineDash(AREA_DASH.map((d) => d * s));
  ctx.stroke();
  ctx.setLineDash([]);
}

/**
 * A circle's path. The `moveTo` matters: WKWebView strokes a path that is one arc alone without
 * its dashes.
 */
function circle(ctx: CanvasRenderingContext2D, c: Point, r: number) {
  ctx.beginPath();
  ctx.moveTo(c.x + r, c.y);
  ctx.arc(c.x, c.y, r, 0, 2 * Math.PI);
}

/** A hidden place's ring round what marks it. */
function hiddenRing(ctx: CanvasRenderingContext2D, c: Point, r: number, s: number) {
  circle(ctx, c, r);
  ctx.lineWidth = Math.max(1, s * DOT_RING_LINE);
  ctx.setLineDash(HIDDEN_DASH.map((d) => d * s));
  ctx.stroke();
  ctx.setLineDash([]);
}

/**
 * The place's icon in the ink, or, with its file missing, a dashed box over the file's name.
 * While the file is still loading nothing is drawn. Returns how far the mark reaches from the
 * place to the side, where the name goes, and downwards, where an area's name goes.
 */
function drawPlaceIcon(
  ctx: CanvasRenderingContext2D,
  path: string,
  c: Point,
  s: number,
  hidden: boolean,
  state: LocationsState,
  env: RenderEnv,
): { x: number; y: number } {
  const { ink, paper, face } = state;
  const side = s * ICON_SIDE;
  const mask = env.icons?.get(path);
  const size = mask ? iconSize(mask, side) : { w: side, h: side };
  const ring = Math.hypot(size.w, size.h) / 2 + s * ICON_RING_PAD;
  const reach = { x: hidden ? ring : size.w / 2, y: hidden ? ring : size.h / 2 };
  if (mask) {
    const insides = state.listed === false ? env.icons?.get(insidesOf(path)) : undefined;
    if (insides) drawIcon(ctx, insides, paper, c.x, c.y, size, env.deviceScale ?? 1);
    drawIcon(ctx, mask, ink, c.x, c.y, size, env.deviceScale ?? 1);
  } else if (mask === null) {
    ctx.beginPath();
    ctx.rect(c.x - side / 2, c.y - side / 2, side, side);
    ctx.lineWidth = Math.max(1, s * MISSING_LINE);
    ctx.setLineDash(HIDDEN_DASH.map((d) => d * s));
    ctx.stroke();
    ctx.setLineDash([]);
    const file = path.split(/[\\/]/).pop() ?? path;
    const y = c.y + reach.y + s * NOTE_SIZE * 0.5 + s * PAD * 0.5;
    ctx.font = faceFont(face, s * NOTE_SIZE);
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    styledText(ctx, file, c.x, y, s * NOTE_SIZE, state.labelStyle, s, paper, ink);
    reach.y += s * MISSING_DROP;
  }
  if (hidden) hiddenRing(ctx, c, ring, s);
  return reach;
}

/** Where a place's marker sits: its hex, or the middle of an area's hexes. */
export function anchorOf(hexes: readonly Axial[], layout: Layout): Point {
  const pts = hexes.map((h) => toPoint(h, layout));
  return {
    x: pts.reduce((t, p) => t + p.x, 0) / pts.length,
    y: pts.reduce((t, p) => t + p.y, 0) / pts.length,
  };
}

const placesOf = (state: LocationsState) => state.locations.filter((loc) => loc.hexes.length > 0);

export const LocationsAdapter: LayerAdapter<LocationsState> = {
  title: 'Locations',
  drawMain(ctx, state, env) {
    const layout = layoutOf(env);
    const { ink } = state;
    for (const loc of placesOf(state)) {
      if (loc.hexes.length < 2) continue;
      ctx.save();
      if (loc.hidden) ctx.globalAlpha *= HIDDEN_ALPHA;
      if (env.ground) env.ground.tint(ctx, (to) => drawArea(to, loc.hexes, layout, ink));
      else drawArea(ctx, loc.hexes, layout, ink);
      ctx.restore();
    }
  },
  drawOverGrid(ctx, state, env) {
    const layout = layoutOf(env);
    const { face } = state;
    const caps = faceCaps(face);
    for (const loc of placesOf(state)) {
      const area = loc.hexes.length > 1;
      const c = anchorOf(loc.hexes, layout);
      // markers and names scale with the hex, the layer's size and the place's own
      const s = markerUnit(layout.size, state.size, loc.size);
      // the mark takes one ink as a whole; over dark ground its paper is the plain ink
      const g = env.ground;
      const dark = g?.isDark(c.x - s * RING, c.y - s * RING, s * RING * 2, s * RING * 2);
      let ink = dark ? g!.ink : state.ink;
      let paper = dark ? state.ink : state.paper;
      ctx.save();
      if (loc.hidden) ctx.globalAlpha *= HIDDEN_ALPHA;
      ctx.fillStyle = ink;
      ctx.strokeStyle = ink;
      let reach = 0;
      // how far down the mark goes, where an area's name sits under it
      let below = 0;
      if (loc.icon) {
        // a set icon is the marker, whatever the layer's Marker says
        const r = drawPlaceIcon(ctx, loc.icon, c, s, loc.hidden, { ...state, ink, paper }, env);
        reach = r.x;
        below = r.y;
      } else if (loc.marker === 'number' && loc.number !== null) {
        circle(ctx, c, s * RING);
        ctx.fillStyle = paper;
        ctx.fill();
        ctx.lineWidth = Math.max(1, s * RING_LINE);
        if (loc.hidden) ctx.setLineDash(HIDDEN_DASH.map((d) => d * s));
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.fillStyle = ink;
        ctx.font = faceFont(face, s * NUMBER_SIZE);
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(String(loc.number), c.x, c.y);
        reach = s * RING;
        below = reach;
      } else if (loc.marker !== 'none') {
        ctx.beginPath();
        ctx.arc(c.x, c.y, s * DOT, 0, 2 * Math.PI);
        ctx.fill();
        if (loc.hidden) hiddenRing(ctx, c, s * RING, s);
        reach = s * (loc.hidden ? RING : DOT);
        below = reach;
      }
      if (state.showLabels && loc.name) {
        // a point's name sits beside its marker; an area's is centred, under the marker
        const beside = !area && (loc.marker !== 'none' || !!loc.icon);
        const note = loc.note?.trim();
        const name = caps ? loc.name.toUpperCase() : loc.name;
        const gap = reach + s * NAME_GAP;
        // the other side, when the trim would cut the name on this one and there is room
        let left = false;
        if (beside && state.trim) {
          ctx.font = faceFont(face, s * NOTE_SIZE);
          const noteWidth = note ? textWidth(ctx, note) : 0;
          ctx.font = faceFont(face, s * NAME_SIZE);
          const width = Math.max(textWidth(ctx, name), noteWidth);
          left = c.x + gap + width > env.size.w - state.trim && c.x - gap - width >= state.trim;
        }
        const x = beside ? (left ? c.x - gap : c.x + gap) : c.x;
        ctx.textAlign = beside ? (left ? 'right' : 'left') : 'center';
        ctx.textBaseline = 'middle';
        const style = state.labelStyle;
        ctx.font = faceFont(face, s * NAME_SIZE);
        const middle = area && below > 0 ? c.y + below + s * NAME_SIZE * UNDER_MARKER : c.y;
        const y = note ? middle - s * NAME_SIZE * NAME_RISE : middle;
        // and so does the name, with its note
        if (g) {
          const wide = textWidth(ctx, name);
          const from =
            x - (ctx.textAlign === 'left' ? 0 : ctx.textAlign === 'right' ? wide : wide / 2);
          const under = g.isDark(from, y - (s * NAME_SIZE) / 2, wide, s * NAME_SIZE);
          ink = under ? g.ink : state.ink;
          paper = under ? state.ink : state.paper;
        }
        styledText(ctx, name, x, y, s * NAME_SIZE, style, s, paper, ink);
        if (note) {
          ctx.font = faceFont(face, s * NOTE_SIZE);
          styledText(
            ctx,
            note,
            x,
            middle + s * NAME_SIZE * NOTE_DROP,
            s * NOTE_SIZE,
            style,
            s,
            paper,
            ink,
          );
        }
      }
      ctx.restore();
    }
  },
  getInvalidationKey(s) {
    return JSON.stringify([
      'locations',
      s.locations,
      s.showLabels,
      s.listed,
      s.labelStyle,
      s.size,
      s.face,
      s.ink,
      s.paper,
      s.trim,
    ]);
  },
};

export const LocationsType = {
  id: 'locations',
  title: 'Locations',
  adapter: LocationsAdapter,
} as const;
