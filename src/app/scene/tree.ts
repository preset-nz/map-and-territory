// What the scene panel shows and offers for each node: pure, so it is tested without React.

/** The part of a mirror row the panel reads. */
export interface TreeRow {
  id: string;
  path: string;
  type: string;
  values?: Record<string, unknown>;
  orders?: Record<string, string[]>;
  refs?: Record<string, { node?: string; file?: string }>;
}

/** Whether the campaign is a booklet of pages rather than a collection of maps (epic 32). */
export function isBooklet(campaign: TreeRow | undefined): boolean {
  const b = campaign?.values?.booklet;
  return typeof b === 'string' && b !== 'none';
}

/** The map a page shows, by id; null for a blank page. */
export function pageMap(page: TreeRow | undefined): string | null {
  return page?.refs?.map?.node ?? null;
}

/** The maps on no page, in `maps` order: what a page can take. */
export function mapsOffPages(
  maps: readonly string[],
  pages: readonly (TreeRow | undefined)[],
): string[] {
  const on = new Set(pages.map(pageMap).filter((m): m is string => m !== null));
  return maps.filter((m) => !on.has(m));
}

const TITLES: Record<string, string> = {
  campaign: 'Campaign',
  map: 'Map',
  paper: 'Paper',
  hexgrid: 'Hex Grid',
  'hex-noise': 'Hex Noise',
  freeform: 'Freeform',
  outline: 'Outline',
  hatch: 'Hatch',
  page: 'Page',
  title: 'Title',
  compass: 'Compass',
};

/** Furniture kinds: in the map's `furniture`, drawn after `layers` (map furniture §1). */
export const FURNITURE_KINDS = new Set(['title', 'compass']);

const ANCHORS = new Set(['paper', 'hexgrid']);

/** The row's `name`, or its kind's title when it has none (paper has none). */
export function displayName(row: TreeRow): string {
  const name = row.values?.name;
  return typeof name === 'string' && name.trim() !== '' ? name : (TITLES[row.type] ?? row.type);
}

/**
 * What a hatch layer's row shows of its link (epic 35 story 10): the source's name for the
 * tooltip, `null` when the layer is not hatching an existing node (a disconnected layer, or one
 * whose source was deleted). The layer list keeps it flat; the Hatching section shows the link.
 */
export function hatchLink(row: TreeRow, source: TreeRow | undefined): { title: string } | null {
  if (row.type !== 'hatch' || !row.refs?.source?.node || !source) return null;
  return { title: `Hatches ${displayName(source)}` };
}

/** How the Hatching section nests: each hatch with its source, or each source with its hatches. */
export type HatchingMode = 'hatch' | 'source';

/** The guide line a child row draws from its parent's icon: alone, first, middle or last of several. */
export type HatchingLine = 'only' | 'first' | 'middle' | 'last';

/** One row of the scene panel's Hatching section (epic 35 story 13). */
export interface HatchingRow {
  /** Unique within the section: a layer can be a parent here and a child elsewhere, or a child under several. */
  key: string;
  /** The layer this row shows and selects. */
  layer: string;
  role: 'parent' | 'child';
  /** A parent with children under it has a fold arrow. */
  foldable: boolean;
  /** Set on children. */
  line?: HatchingLine;
}

/**
 * The Hatching section, from the map's layers (top first). By hatch: every hatch layer, each
 * followed by its source unless folded. By source: every source once, in the order its first
 * hatch comes, followed by its hatches unless folded. A hatch with no source, or whose source
 * node is gone, is a lone row (last, by source). A source shared by several hatches appears
 * under each, by hatch. Empty when no layer is a hatch. `folded` holds the parents' layer ids.
 */
export function hatchingRows(
  layerIds: readonly string[],
  node: (id: string) => TreeRow | undefined,
  mode: HatchingMode = 'hatch',
  folded: ReadonlySet<string> = new Set(),
): HatchingRow[] {
  const hatches = layerIds.filter((id) => node(id)?.type === 'hatch');
  const sourceOf = (id: string): string | undefined => {
    const src = node(id)?.refs?.source?.node;
    return src && node(src) !== undefined ? src : undefined;
  };
  const out: HatchingRow[] = [];
  if (mode === 'hatch') {
    for (const id of hatches) {
      const src = sourceOf(id);
      out.push({ key: `hatch:${id}`, layer: id, role: 'parent', foldable: !!src });
      if (src && !folded.has(id))
        out.push({ key: `source:${id}`, layer: src, role: 'child', foldable: false, line: 'only' });
    }
    return out;
  }
  const bySource = new Map<string, string[]>();
  const lone: string[] = [];
  for (const id of hatches) {
    const src = sourceOf(id);
    if (!src) lone.push(id);
    else bySource.set(src, [...(bySource.get(src) ?? []), id]);
  }
  for (const [src, kids] of bySource) {
    out.push({ key: `source:${src}`, layer: src, role: 'parent', foldable: true });
    if (folded.has(src)) continue;
    kids.forEach((id, i) => {
      const line: HatchingLine =
        kids.length === 1 ? 'only' : i === 0 ? 'first' : i === kids.length - 1 ? 'last' : 'middle';
      out.push({ key: `hatch:${src}:${id}`, layer: id, role: 'child', foldable: false, line });
    });
  }
  for (const id of lone)
    out.push({ key: `hatch:${id}`, layer: id, role: 'parent', foldable: false });
  return out;
}

/** A map's layers as the panel lists them: top first, the reverse of the stored z-order. */
export function layersTopFirst(map: TreeRow | undefined): string[] {
  return [...(map?.orders?.layers ?? [])].reverse();
}

/**
 * A map's furniture as the panel lists it: top first, above the layers. rhizome keeps no empty
 * order, so a map without furniture has no `furniture` at all.
 */
export function furnitureTopFirst(map: TreeRow | undefined): string[] {
  return [...(map?.orders?.furniture ?? [])].reverse();
}

export interface RowActions {
  rename: boolean;
  /** Present when the row can be shown and hidden; the value is whether it is visible now. */
  visible?: boolean;
  duplicate: boolean;
  delete: boolean;
}

/** What a row offers. The anchors only show and hide (paper not even that); Rust refuses the rest anyway. */
export function actionsFor(row: TreeRow): RowActions {
  const v = row.values?.visible;
  const visible = typeof v === 'boolean' ? v : undefined;
  if (row.type === 'campaign') return { rename: true, duplicate: false, delete: false };
  // a location is listed in its layer's order, which a duplicate wouldn't join (epic 28); a
  // page's copy wouldn't join `pages` either, and its map is on one page only (epic 32)
  if (row.type === 'location' || row.type === 'page')
    return { rename: true, duplicate: false, delete: true };
  const anchor = ANCHORS.has(row.type);
  return {
    rename: 'name' in (row.values ?? {}),
    visible,
    duplicate: !anchor,
    delete: !anchor,
  };
}
