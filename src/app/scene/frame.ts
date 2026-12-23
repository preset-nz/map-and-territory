// The projection from the document to the renderer: mirror rows in, a SceneFrame out.
// Pure, so it is tested without a window. Object model: guidance
// projects/map-and-territory/design/object-model.md, "The mirror and the SceneFrame".

import type { HatchStyle, HatchStyles } from '@/layers/adapters/hatch';
import type { NoiseCells } from '@/layers/adapters/hex-noise';
import type { HexNames } from '@/layers/adapters/hexgrid';
import type { LocationMarker, PlacedLocation } from '@/layers/adapters/locations';
import { MUTED_INK_ALPHA } from '@/layers/adapters/title';
import { BUILTIN_LAYER_TYPES } from '@/layers/builtin';
import { DefaultPalette } from '@/palettes/defaults';
import type { MapPalette, TerrainCategory } from '@/palettes/types';
import type { PaperSpec, SceneFrame, SceneLayer } from '@/render/types';
import type { Camera } from '../view/camera';
import { cssColour } from './colour';
import { decodeChunk, type Voxel } from './voxels';

export { cssColour };

/** The part of a `@preset.nz/pom` row the frame reads. A pom `Row` fits it as it is. */
export interface FrameRow {
  id: string;
  type: string;
  /** The node's path; its last segment names a chunk. */
  path?: string;
  values?: Record<string, unknown>;
  refs?: Record<string, { file?: string; node?: string }>;
  orders?: Record<string, string[]>;
}

/** Where rows come from: the pom `Mirror` fits it. */
export interface RowSource {
  node(id: string): FrameRow | undefined;
  nodeAt(path: string): FrameRow | undefined;
  /** What Rust derived from the same tree (`Derived`, `derived.rs`), once the mirror has it. */
  readonly projection?: unknown;
}

/**
 * What the frame reads of the mirrored `Derived`, by node id: each location's number and each
 * map's paper size. The rules are Rust's (`locations::places`, `print::paper_size`); the
 * frame only looks them up.
 */
interface FrameProjection {
  numbers?: Record<string, number>;
  /** Each map's paper in paper px, and its trim on the shapes made to be trimmed. */
  papers?: Record<string, { w: number; h: number; trim?: number }>;
  /** Each map's grid ink as a CSS colour, by map id (Rust's `print::grid_ink`). */
  inks?: Record<string, string>;
  /** How each terrain hatches: palette node id, then terrain id (Rust's `hatch::styles`). */
  hatch?: HatchStyles;
  /** The hexes each Hex Noise layer covers, by layer id (Rust's `noise.rs`). */
  noise?: Record<string, NoiseCells>;
  /** Each compass's four words, north, east, south, west, by node id (Rust's `compass.rs`). */
  compass?: Record<string, string[]>;
  /** Each map's named hexes, by map id (Rust's `coords.rs`). */
  coordinates?: Record<string, HexNames>;
}

const projectionOf = (rows: RowSource): FrameProjection => {
  const p = rows.projection;
  return typeof p === 'object' && p !== null ? (p as FrameProjection) : {};
};

/** The part of the registry schema the frame reads: which values are colours. */
export interface FrameSchema {
  types: { name: string; values?: { key: string; kind: string }[] }[];
}

export const CAMPAIGN_PATH = '/campaign/campaign';
export const MAPS_PATH = '/maps';

/** A hatch layer's cells when its source isn't a freeform layer: one object, so the state stays put. */
const NO_CELLS: Record<string, Voxel> = {};

const IDENTITY_CAMERA = { x: 0, y: 0, zoom: 1 };
const TERRAINS: TerrainCategory[] = ['water', 'plains', 'forest', 'hills', 'mountains'];

/** What a title prints when neither it nor its map has a name (disco-03, Values). */
export const UNTITLED_MAP = 'Untitled map';
export { MUTED_INK_ALPHA };

/** A CSS hex colour at `alpha` times its own alpha; anything else is returned as it is. */
export function withAlpha(css: string, alpha: number): string {
  const m = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(css);
  if (!m) return css;
  const a = (m[2] ? Number.parseInt(m[2], 16) / 255 : 1) * alpha;
  const aa = Math.round(Math.min(1, Math.max(0, a)) * 255)
    .toString(16)
    .padStart(2, '0');
  return `#${m[1]}${aa}`;
}

/**
 * A title's words (map furniture §4): its `title` when not blank, else the map's `name`, else
 * "Untitled map", muted. Resolved here, not in Rust, until `furniture::resolve` exists.
 */
export function resolveTitle(title: unknown, mapName: unknown): { text: string; muted: boolean } {
  if (typeof title === 'string' && title.trim() !== '') return { text: title, muted: false };
  if (typeof mapName === 'string' && mapName.trim() !== '') return { text: mapName, muted: false };
  return { text: UNTITLED_MAP, muted: true };
}

/** A furniture value that may follow the map's sheet style (map furniture §3): `map` takes the map's. */
export function sheetStyle(own: unknown, map: unknown): string {
  return (own === 'map' ? map : own) as string;
}

/** Each kind's colour-valued keys, from the schema the view carries. */
export function colourKeys(schema: FrameSchema | null | undefined): Map<string, Set<string>> {
  const out = new Map<string, Set<string>>();
  for (const t of schema?.types ?? []) {
    const keys = (t.values ?? []).filter((v) => v.kind === 'colour').map((v) => v.key);
    if (keys.length) out.set(t.name, new Set(keys));
  }
  return out;
}

/** The first map in `maps` order, the active map until something chooses another. */
export function defaultMapId(rows: RowSource): string | null {
  return rows.nodeAt(MAPS_PATH)?.orders?.maps?.[0] ?? null;
}

/**
 * After an undo or redo: the map to make active, when every change lies under one map other
 * than the active one (epic 11's "undo shows what it changed"). `null` leaves it as it is.
 */
export function mapToFollow(
  changes: readonly { path: string }[],
  rows: RowSource,
  activeMapId: string | null,
): string | null {
  let mapPath: string | null = null;
  for (const c of changes) {
    const parts = c.path.split('/');
    if (parts[1] !== MAPS_PATH.slice(1) || !parts[2]) return null;
    const p = `${MAPS_PATH}/${parts[2]}`;
    if (mapPath !== null && p !== mapPath) return null;
    mapPath = p;
  }
  if (mapPath === null) return null;
  const id = rows.nodeAt(mapPath)?.id ?? null;
  return id !== null && id !== activeMapId ? id : null;
}

/** The outline tool's preview: which path is open and the corner near the pointer. */
export interface OutlinePreview {
  layerId: string | null;
  active: boolean;
  hover: { hex: { q: number; r: number }; corner: number } | null;
}

/** What a frame is for, beyond the map and the window. */
export interface BuildOptions {
  /** The outline tool's preview. */
  preview?: OutlinePreview;
  /** The window's camera; the identity without one. */
  camera?: Camera;
  /** Build for print: places whose stored `hidden` is true are left out (their numbers stay on
   * the others), as they are the owner's secrets (epic 28). */
  print?: boolean;
  /** The paper edge's colour (`paper-edge.ts`); the screen's only. */
  paperEdge?: string;
}

export interface FrameBuilder {
  /**
   * The frame to draw, or null while there is nothing to draw it on: no map, or no paper yet.
   * The paper's size is Rust's (the projection's), mirrored in the same commit as the rows, so
   * no frame is built before it arrives and the canvas stays as it is cleared.
   */
  build(
    rows: RowSource,
    mapId: string | null,
    size: { w: number; h: number },
    pixelRatio: number,
    options?: BuildOptions,
  ): SceneFrame | null;
}

interface StoredPath {
  corners: { q: number; r: number; corner: number }[];
  closed: boolean;
}

/** An outline layer's `paths` as the adapter reads them: nested hexes, a path id. */
function adapterPaths(value: unknown) {
  const paths = Array.isArray(value) ? (value as StoredPath[]) : [];
  return paths.map((p, i) => ({
    id: `path-${i}`,
    closed: p.closed,
    corners: p.corners.map((c) => ({ hex: { q: c.q, r: c.r }, corner: c.corner })),
  }));
}

/**
 * A frame builder with its memo. A layer whose row object is unchanged keeps its `state`
 * object, and a palette whose row is unchanged keeps its `MapPalette`, so the renderer's
 * keys and delta frames see only what moved. Rows are immutable: a patch replaces a row.
 */
export function createFrameBuilder(schema: FrameSchema | null | undefined): FrameBuilder {
  const colours = colourKeys(schema);
  const states = new WeakMap<FrameRow, Record<string, unknown>>();
  const palettes = new WeakMap<FrameRow, MapPalette>();
  const chunkCells = new WeakMap<FrameRow, Record<string, Voxel>>();
  // the cells gathered from a layer's own chunks, kept while neither its row's chunk list nor any
  // chunk row changed (a freeform layer's, or a disconnected hatch layer's)
  const gathered = new WeakMap<FrameRow, { chunks: FrameRow[]; cells: Record<string, Voxel> }>();
  // a freeform layer's state, kept while its row and its cells are the same objects
  const freeform = new WeakMap<
    FrameRow,
    { cells: Record<string, Voxel>; state: Record<string, unknown> }
  >();

  const cellsOfChunk = (row: FrameRow): Record<string, Voxel> => {
    const known = chunkCells.get(row);
    if (known) return known;
    const name = row.path?.split('/').pop() ?? '';
    const cells = decodeChunk(name, row.values?.voxels);
    chunkCells.set(row, cells);
    return cells;
  };

  /** The cells of the chunks a layer lists in its `chunks` order: the same object while they are. */
  const ownCells = (rows: RowSource, row: FrameRow): Record<string, Voxel> => {
    const chunks = (row.orders?.chunks ?? [])
      .map((id) => rows.node(id))
      .filter((c): c is FrameRow => c !== undefined);
    const known = gathered.get(row);
    if (
      known &&
      known.chunks.length === chunks.length &&
      known.chunks.every((c, i) => c === chunks[i])
    ) {
      return known.cells;
    }
    const cells: Record<string, Voxel> = {};
    for (const c of chunks) Object.assign(cells, cellsOfChunk(c));
    gathered.set(row, { chunks, cells });
    return cells;
  };

  /** A freeform layer's adapter state: its values plus `cells` gathered from its chunks. */
  const freeformState = (rows: RowSource, row: FrameRow): Record<string, unknown> => {
    const cells = ownCells(rows, row);
    const known = freeform.get(row);
    if (known && known.cells === cells) return known.state;
    // the image's path as written: a reference's file, never bytes
    const texture = row.refs?.texture?.file;
    const state = { ...stateOf(row), cells, ...(texture ? { texture } : {}) };
    freeform.set(row, { cells, state });
    return state;
  };

  /**
   * A hatch layer's adapter state (epic 35 story 3b): its values plus what it hatches. `cells`
   * are the source layer's own (the same object while that layer's state is kept, so an unrelated
   * edit leaves this state alone); `styles` are the projection's table for the map's palette,
   * Rust's and never re-derived here; `fills` are the palette's colours by terrain id, for the
   * ink, with the five base types as keys too for cells that carry one (until epic 26's
   * resolver). A source that is gone, or is neither a freeform layer nor a Hex Noise layer,
   * hatches nothing. A noise source's cells are the projection's hexes (Rust's `noise.rs`) in the
   * style key Rust resolved for them: the terrain painted, or in shape mode the shading style with
   * each hex's tone and grey.
   */
  const hatches = new WeakMap<
    FrameRow,
    {
      source: object;
      excluded: unknown;
      cells: object;
      styles: string;
      fills: string;
      gridInk: string;
      state: Record<string, unknown>;
    }
  >();
  const stylesText = new WeakMap<object, string>();
  // the cells a Hex Noise source hatches, kept by layer while the noise's key, its resolved
  // style key and its tone hold: a seed, frequency or threshold change gives new cells
  const noiseCells = new Map<
    string,
    { key: string; terrain: string | undefined; shade: string; cells: Record<string, Voxel> }
  >();
  const noiseSourceCells = (
    source: FrameRow,
    carried: NoiseCells | undefined,
  ): Record<string, Voxel> => {
    if (!carried) return NO_CELLS;
    const shade = carried.shadeKey ?? '';
    const known = noiseCells.get(source.id);
    if (
      known &&
      known.key === carried.key &&
      known.terrain === carried.terrain &&
      known.shade === shade
    ) {
      return known.cells;
    }
    // Rust resolved the style key (the terrain painted, or the shading style) and, in shape
    // mode, each hex's tone and grey; they are copied here, not worked out
    const cells: Record<string, Voxel> = {};
    for (let i = 0; i < carried.q.length; i++) {
      const cell: Voxel = carried.terrain === undefined ? {} : { terrainId: carried.terrain };
      const tone = carried.tone?.[i];
      const grey = carried.grey?.[i];
      if (tone !== undefined && grey !== undefined) {
        cell.tone = tone;
        cell.color = greyCss(grey);
      }
      cells[`${carried.q[i]},${carried.r[i]}`] = cell;
    }
    noiseCells.set(source.id, { key: carried.key, terrain: carried.terrain, shade, cells });
    return cells;
  };

  const hatchState = (
    rows: RowSource,
    row: FrameRow,
    map: FrameRow,
    palette: MapPalette,
    table: HatchStyles | undefined,
    gridInk: string,
    noise: Record<string, NoiseCells> | undefined,
  ): Record<string, unknown> => {
    const source = rows.node(row.refs?.source?.node ?? '');
    // linked: the source's cells, as they are now. Disconnected (no `source`): the layer's own
    // chunks. A source that is gone leaves the layer with no source and no chunks: nothing.
    const sourceCells: Record<string, Voxel> = source
      ? source.type === 'freeform'
        ? (freeformState(rows, source).cells as Record<string, Voxel>)
        : source.type === 'hex-noise'
          ? noiseSourceCells(source, noise?.[source.id])
          : NO_CELLS
      : ownCells(rows, row);
    // the hexes the brush took out (Rust's `excluded` value) are left out of the cells the
    // adapter gets, so the adapter's own diff sees taking one out as that hex going
    const excluded = row.values?.excluded;
    const known = hatches.get(row);
    const cells =
      known && known.source === sourceCells && known.excluded === excluded
        ? (known.cells as Record<string, Voxel>)
        : withoutExcluded(sourceCells, excluded);
    const styles: Record<string, HatchStyle> | undefined =
      table?.[mapTheme(rows, map.id)?.id ?? ''];
    let stylesKey = '';
    if (styles) {
      stylesKey = stylesText.get(styles) ?? JSON.stringify(styles);
      stylesText.set(styles, stylesKey);
    }
    const fills: Record<string, string> = {};
    for (const t of mapTerrains(rows, map.id)) fills[t.id] = t.fill;
    for (const [base, t] of Object.entries(palette.terrain)) fills[base] ??= t.fill;
    const fillsKey = JSON.stringify(fills);
    if (
      known &&
      known.cells === cells &&
      known.styles === stylesKey &&
      known.fills === fillsKey &&
      known.gridInk === gridInk
    ) {
      if (known.source !== sourceCells || known.excluded !== excluded) {
        hatches.set(row, { ...known, source: sourceCells, excluded });
      }
      return known.state;
    }
    const state = { ...stateOf(row), cells, styles: styles ?? {}, fills, gridInk, seed: row.id };
    hatches.set(row, {
      source: sourceCells,
      excluded,
      cells,
      styles: stylesKey,
      fills: fillsKey,
      gridInk,
      state,
    });
    return state;
  };

  /**
   * A hex noise layer's adapter state: in paint mode the terrain the projection resolved for it
   * (Rust's `noise::terrain_of`, never resolved here) as the base type the palette paints, as a
   * stroke paints a cell until cells hold ids (epic 26). Kept while the row and that base type
   * are unchanged.
   */
  const noiseStates = new WeakMap<
    FrameRow,
    { base: string | undefined; cells: NoiseCells | undefined; state: Record<string, unknown> }
  >();
  const noiseState = (
    rows: RowSource,
    map: FrameRow,
    row: FrameRow,
    carried: NoiseCells | undefined,
  ): Record<string, unknown> => {
    const own = stateOf(row);
    let base: string | undefined;
    if (own.mode === 'paint' && carried?.terrain !== undefined) {
      base = mapTerrains(rows, map.id).find((t) => t.id === carried.terrain)?.baseType;
    }
    const known = noiseStates.get(row);
    // the cells Rust derived are keyed by what they depend on: the same key is the same hexes,
    // whatever object the mirror holds them in
    const cells =
      known?.cells && known.cells.key === carried?.key && known.cells.shadeKey === carried?.shadeKey
        ? known.cells
        : carried;
    if (known && known.base === base && known.cells === cells) return known.state;
    const painted = base ? { ...own, terrain: base } : own;
    const state = cells ? { ...painted, cells } : painted;
    noiseStates.set(row, { base, cells, state });
    return state;
  };

  /**
   * The hexgrid's adapter state: its values, and while the map prints names in its hexes, the
   * projection's names (epic 38) with the map's face and the grid's ink. The names are the
   * projection's own object, the first one seen with its key: a later commit mirrors an equal
   * copy, which is not taken up, so the state stays put and nothing is posted again.
   */
  const hexgridStates = new WeakMap<FrameRow, Record<string, unknown>>();
  // by map, across edits of the grid's row that leave the names as they were
  const hexNames = new Map<string, HexNames>();
  const hexgridState = (
    row: FrameRow,
    map: FrameRow,
    ink: string,
    carried: HexNames | undefined,
  ): Record<string, unknown> => {
    const base = stateOf(row);
    if (base.coordinates !== 'cells' || !carried) return base;
    const held = hexNames.get(map.id);
    const names = held?.key === carried.key ? held : carried;
    hexNames.set(map.id, names);
    const face = map.values?.face;
    const known = hexgridStates.get(row);
    if (known && known.names === names && known.face === face && known.ink === ink) return known;
    const state = { ...base, names, face, ink };
    hexgridStates.set(row, state);
    return state;
  };

  /** The paper's adapter state: its values plus the texture's path, kept per row. */
  const paperStates = new WeakMap<FrameRow, Record<string, unknown>>();
  const paperState = (row: FrameRow): Record<string, unknown> => {
    const known = paperStates.get(row);
    if (known) return known;
    const texture = row.refs?.texture?.file;
    const state = texture ? { ...stateOf(row), texture } : stateOf(row);
    paperStates.set(row, state);
    return state;
  };

  /** An image layer's adapter state: its values plus the file's path, kept per row. */
  const imageStates = new WeakMap<FrameRow, Record<string, unknown>>();
  const imageState = (row: FrameRow): Record<string, unknown> => {
    const known = imageStates.get(row);
    if (known) return known;
    const file = row.refs?.file?.file;
    const state = file ? { ...stateOf(row), file } : stateOf(row);
    imageStates.set(row, state);
    return state;
  };

  const stateOf = (row: FrameRow): Record<string, unknown> => {
    const known = states.get(row);
    if (known) return known;
    const keys = colours.get(row.type);
    const state: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(row.values ?? {})) {
      state[k] = keys?.has(k) ? cssColour(v) : v;
    }
    if (row.type === 'outline') state.paths = adapterPaths(row.values?.paths);
    states.set(row, state);
    return state;
  };

  const paletteOf = (row: FrameRow): MapPalette => {
    const known = palettes.get(row);
    if (known) return known;
    const palette = paletteFromRow(row, colours.get(row.type));
    palettes.set(row, palette);
    return palette;
  };

  /** Map, then campaign, then the code fallback. */
  const resolvePalette = (rows: RowSource, map: FrameRow): MapPalette => {
    for (const follower of [map, rows.nodeAt(CAMPAIGN_PATH)]) {
      const id = follower?.refs?.palette?.node;
      const theme = id ? rows.node(id) : undefined;
      if (theme) return paletteOf(theme);
    }
    return DefaultPalette;
  };

  /**
   * A furniture node's adapter state: its values plus what the projection resolves (the title's
   * and the compass's words, `map` face and hand from the map's sheet style, the node's id as
   * its seed, the grid's ink, the paper's colour). Kept while the row and all of those are
   * unchanged, so a pointer move posts nothing.
   */
  const furnitureStates = new WeakMap<FrameRow, { key: string; state: Record<string, unknown> }>();
  const furnitureState = (
    row: FrameRow,
    map: FrameRow,
    ink: string,
    paper: string,
    compass: Record<string, string[]> | undefined,
  ): Record<string, unknown> => {
    const base = stateOf(row);
    const resolved = row.type === 'title' ? resolveTitle(base.title, map.values?.name) : undefined;
    const titleInk = resolved?.muted ? withAlpha(ink, MUTED_INK_ALPHA) : ink;
    const labels = row.type === 'compass' ? compass?.[row.id] : undefined;
    const face = sheetStyle(base.face, map.values?.face);
    const hand = sheetStyle(base.hand, map.values?.hand);
    const key = JSON.stringify([resolved?.text, labels, titleInk, ink, paper, face, hand]);
    const known = furnitureStates.get(row);
    if (known && known.key === key) return known.state;
    const state = {
      ...base,
      ...(resolved ? { resolvedTitle: resolved.text, titleInk, titleMuted: resolved.muted } : {}),
      ...(labels ? { resolvedLabels: labels } : {}),
      face,
      hand,
      seed: row.id,
      ink,
      paper,
    };
    furnitureStates.set(row, { key, state });
    return state;
  };

  /**
   * A locations layer's adapter state (epic 28): its values plus each place in its `locations`
   * order, each with its number from the projection (Rust's; none in a layer that isn't
   * numbered), with the map's face, the grid's ink and the paper's colour. One state: the
   * adapter's `drawMain` draws its areas at the layer's place, `drawOverGrid` its markers and
   * names (see `OVER_GRID`). Kept while the row, its locations and those are unchanged.
   */
  const locationsStates = new WeakMap<
    FrameRow,
    { key: string; children: FrameRow[]; state: Record<string, unknown> }
  >();
  const locationsState = (
    rows: RowSource,
    row: FrameRow,
    map: FrameRow,
    numbers: Record<string, number> | undefined,
    ink: string,
    paper: string,
    trim: number | undefined,
  ): Record<string, unknown> => {
    const children = locationRows(rows, row);
    const base = stateOf(row);
    const face = sheetStyle(base.face, map.values?.face);
    const places = children.map((c) => numbers?.[c.id] ?? null);
    const key = JSON.stringify([places, ink, paper, face, trim]);
    const known = locationsStates.get(row);
    if (
      known &&
      known.key === key &&
      known.children.length === children.length &&
      known.children.every((c, i) => c === children[i])
    ) {
      return known.state;
    }
    const layerMarker = base.marker as LocationMarker;
    const locations: PlacedLocation[] = children.map((c) => {
      const v = c.values ?? {};
      return {
        id: c.id,
        name: v.name as string,
        note: v.note as string,
        hexes: v.hexes as { q: number; r: number }[],
        number: numbers?.[c.id] ?? null,
        marker: layerMarker,
        hidden: v.hidden === true,
        size: v.size as number,
      };
    });
    const state = { ...base, locations, face, ink, paper, ...(trim ? { trim } : {}) };
    locationsStates.set(row, { key, children, state });
    return state;
  };

  return {
    build(rows, mapId, size, pixelRatio, options = {}) {
      const { preview, camera = IDENTITY_CAMERA, print = false, paperEdge } = options;
      const map = mapId ? rows.node(mapId) : undefined;
      if (!map) return null;
      const layers: SceneLayer[] = [];
      const palette = resolvePalette(rows, map);
      // locations print in the grid's ink on the paper's colour, which come later in `layers`
      const order = map.orders?.layers ?? [];
      const gridRow = order.map((id) => rows.node(id)).find((r) => r?.type === 'hexgrid');
      const paperRow = order.map((id) => rows.node(id)).find((r) => r?.type === 'paper');
      const derived = projectionOf(rows);
      const paperSize = derived.papers?.[map.id];
      if (!gridRow || !paperRow || !paperSize) return null;
      // Rust's `print::grid_ink`: the printed key is set in the same colour
      const ink = derived.inks?.[map.id] ?? DefaultPalette.grid.line;
      const paper: PaperSpec = { size: paperSize, color: stateOf(paperRow).color as string };
      const paperColour = paper.color;
      // the second entry of each layer whose kind declares `drawOverGrid` (epic 28)
      const overGrid: SceneLayer[] = [];
      for (const id of order) {
        const row = rows.node(id);
        if (!row) continue;
        if (row.type === 'locations') {
          const whole = locationsState(
            rows,
            row,
            map,
            derived.numbers,
            ink,
            paperColour,
            paperSize.trim,
          );
          // built once: both entries (the areas and the over-grid marks) share this object
          const state = print ? withoutHiddenPlaces(whole) : whole;
          const visible = state.visible !== false;
          const entry: SceneLayer = { id, type: row.type, visible, state };
          layers.push(entry);
          if (OVER_GRID.has(row.type)) overGrid.push({ ...entry, pass: 'over-grid' });
          continue;
        }
        let state =
          row.type === 'freeform'
            ? freeformState(rows, row)
            : row.type === 'paper'
              ? paperState(row)
              : row.type === 'hexgrid'
                ? hexgridState(row, map, ink, derived.coordinates?.[map.id])
                : row.type === 'hex-noise'
                  ? noiseState(rows, map, row, derived.noise?.[row.id])
                  : row.type === 'image'
                    ? imageState(row)
                    : row.type === 'hatch'
                      ? hatchState(rows, row, map, palette, derived.hatch, ink, derived.noise)
                      : stateOf(row);
        if (row.type === 'outline' && preview?.layerId === id) {
          // tool state rides on a copy, so the row's memoised state stays clean
          const paths = state.paths as { id: string; closed: boolean }[];
          const open = preview.active ? paths[paths.length - 1] : undefined;
          state = {
            ...state,
            activePathId: open && !open.closed ? open.id : null,
            hoverCorner: preview.hover,
          };
        }
        const entry: SceneLayer = { id, type: row.type, visible: state.visible !== false, state };
        layers.push(entry);
        if (OVER_GRID.has(row.type)) overGrid.push({ ...entry, pass: 'over-grid' });
      }
      layers.push(...overGrid);
      // Furniture after the grid, so no grid line crosses it (map furniture §1). One array: the
      // backend draws it in order and knows nothing of the two orders.
      for (const id of map.orders?.furniture ?? []) {
        const row = rows.node(id);
        if (!row) continue;
        const state = furnitureState(row, map, ink, paper.color, derived.compass);
        layers.push({ id, type: row.type, visible: state.visible !== false, state });
      }
      return { size, pixelRatio, paper, camera, layers, palette, paperEdge };
    },
  };
}

/** A grey level (0..255, from Rust) as a CSS colour. */
const greyCss = (g: number): string => {
  const h = g.toString(16).padStart(2, '0');
  return `#${h}${h}${h}`;
};

/** A hatch layer's cells: its source's, less the hexes in its `excluded` list. */
export function withoutExcluded(
  cells: Record<string, Voxel>,
  excluded: unknown,
): Record<string, Voxel> {
  if (!Array.isArray(excluded) || excluded.length === 0) return cells;
  const out = { ...cells };
  for (const h of excluded as { q: number; r: number }[]) delete out[`${h.q},${h.r}`];
  return out;
}

/** A locations state without its hidden places. The rest keep their numbers. */
function withoutHiddenPlaces(state: Record<string, unknown>): Record<string, unknown> {
  const all = state.locations as PlacedLocation[];
  const shown = all.filter((l) => !l.hidden);
  return shown.length === all.length ? state : { ...state, locations: shown };
}

/** Layer kinds that declare a pass above the grid (`LayerAdapter.drawOverGrid`). */
const OVER_GRID = new Set(
  BUILTIN_LAYER_TYPES.filter((t) => t.adapter.drawOverGrid).map((t) => t.id),
);

/** A locations layer's places, in its `locations` order. */
function locationRows(rows: RowSource, layer: FrameRow): FrameRow[] {
  return (layer.orders?.locations ?? [])
    .map((id) => rows.node(id))
    .filter((c): c is FrameRow => c !== undefined);
}

interface TerrainEntry {
  id?: string;
  traits?: unknown[];
  baseType?: string;
  name?: string;
  colour?: unknown;
}

/** A `palette` node as the 2025 `MapPalette`: the first terrain of each base type, the grid line. */
function paletteFromRow(row: FrameRow, keys: Set<string> | undefined): MapPalette {
  const v = row.values ?? {};
  const terrain = { ...DefaultPalette.terrain };
  const seen = new Set<string>();
  for (const t of (v.terrains as TerrainEntry[] | undefined) ?? []) {
    const base = t.baseType as TerrainCategory | undefined;
    if (!base || !TERRAINS.includes(base) || seen.has(base)) continue;
    const fill = cssColour(t.colour);
    if (!fill) continue;
    seen.add(base);
    terrain[base] = { fill, label: t.name };
  }
  const line = keys?.has('gridLine') ? cssColour(v.gridLine) : undefined;
  return { terrain, grid: { line: line ?? DefaultPalette.grid.line } };
}

/** The theme a map draws with, by the cascade (map, then campaign); none for the code fallback. */
export function mapTheme(rows: RowSource, mapId: string | null): FrameRow | undefined {
  const map = mapId ? rows.node(mapId) : undefined;
  for (const follower of [map, rows.nodeAt(CAMPAIGN_PATH)]) {
    const id = follower?.refs?.palette?.node;
    const theme = id ? rows.node(id) : undefined;
    if (theme) return theme;
  }
  return undefined;
}

/** A map's palette by the cascade (map, then campaign, then the fallback), unmemoised: for UI. */
export function mapPalette(
  rows: RowSource,
  mapId: string | null,
  schema: FrameSchema | null | undefined,
): MapPalette {
  const theme = mapTheme(rows, mapId);
  return theme ? paletteFromRow(theme, colourKeys(schema).get(theme.type)) : DefaultPalette;
}

/** The name of the theme a map draws with, by the same cascade; null for the code fallback. */
export function mapPaletteName(rows: RowSource, mapId: string | null): string | null {
  const theme = mapTheme(rows, mapId);
  if (!theme) return null;
  return typeof theme.values?.name === 'string' ? theme.values.name : null;
}

/** What the hex at `hex` is called on this map (Rust's `coords.rs`); null where it has no name. */
export function hexName(
  rows: RowSource,
  mapId: string,
  hex: { q: number; r: number },
): string | null {
  const names = projectionOf(rows).coordinates?.[mapId];
  if (!names) return null;
  const i = names.q.findIndex((q, at) => q === hex.q && names.r[at] === hex.r);
  return names.name[i] ?? null;
}

/** A setting's colour that isn't a terrain, as the strip's second row shows it. */
export interface RoleSwatch {
  key: string;
  label: string;
  fill: string;
}

/** The setting's colours beside its terrains, in the strip's order, until roles (epic 30 story 3). */
const ROLES: [key: string, label: string][] = [
  ['background', 'Background'],
  ['gridLine', 'Grid line'],
  ['primary', 'Primary'],
  ['secondary', 'Secondary'],
  ['accent', 'Accent'],
];

/** The setting's other colours, by the cascade; the fallback has only its grid line. */
export function mapRoles(rows: RowSource, mapId: string | null): RoleSwatch[] {
  const theme = mapTheme(rows, mapId);
  if (!theme) return [{ key: 'gridLine', label: 'Grid line', fill: DefaultPalette.grid.line }];
  return ROLES.flatMap(([key, label]) => {
    const fill = cssColour(theme.values?.[key]);
    return fill ? [{ key, label, fill }] : [];
  });
}

/** One of a palette's terrains as the palette strip shows it. */
export interface TerrainSwatch {
  id: string;
  name: string;
  baseType: TerrainCategory;
  traits: string[];
  fill: string;
}

/**
 * Every terrain of the palette a map draws with, in palette order (epic 30): what it is called,
 * what it is underneath and how it looks. The code fallback gives its five, one per base type.
 * A terrain with an unknown base type or no colour is left out, as the renderer leaves it out.
 */
export function mapTerrains(rows: RowSource, mapId: string | null): TerrainSwatch[] {
  const theme = mapTheme(rows, mapId);
  if (!theme) {
    return TERRAINS.map((t) => ({
      id: t,
      name: DefaultPalette.terrain[t].label ?? t,
      baseType: t,
      traits: [],
      fill: DefaultPalette.terrain[t].fill,
    }));
  }
  const out: TerrainSwatch[] = [];
  for (const [i, t] of ((theme.values?.terrains as TerrainEntry[] | undefined) ?? []).entries()) {
    const base = t.baseType as TerrainCategory | undefined;
    const fill = cssColour(t.colour);
    if (!base || !TERRAINS.includes(base) || !fill) continue;
    out.push({
      id: t.id || `${i}`,
      name: t.name || base,
      baseType: base,
      traits: Array.isArray(t.traits)
        ? t.traits.filter((x): x is string => typeof x === 'string')
        : [],
      fill,
    });
  }
  return out;
}
