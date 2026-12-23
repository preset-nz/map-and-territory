// The app's typed reading of the document mirror: what a row is to the app, and selectors that
// re-render a component only when what it reads changes. `@preset.nz/pom`'s hooks compare rows
// and order lists by identity, and the mirror makes new ones for any edit to their node.
import { type Mirror, useMirror } from '@preset.nz/pom';
import { useRef, useSyncExternalStore } from 'react';
import { mapListed, mapStack, type RowSource, settingFacts } from './scene/frame';
import {
  type HatchingMode,
  type HatchingRow,
  hatchingRows,
  mapsOffPages,
  type TreeRow,
} from './scene/tree';
import type { StoredPath } from './tools/outline';

export const PAGES_PATH = '/pages';

/** A node as the app reads it. A pom `Row` fits it as it is. */
export type DocRow = TreeRow & { parent?: string | null };

/** Where those come from: the pom `Mirror` fits it, so it is passed as it is, never cast. */
export interface DocRows extends RowSource {
  node(id: string): DocRow | undefined;
  nodeAt(path: string): DocRow | undefined;
}

/** The selected layer's id, path and stored paths, when it is an outline layer. */
export function outlineLayer(
  rows: Pick<DocRows, 'node'>,
  id: string,
): { id: string; at: string; paths: StoredPath[] } | null {
  const row = rows.node(id);
  if (row?.type !== 'outline') return null;
  const paths = row.values?.paths;
  // the model checks the value's shape (the outline kind); the wire only says JSON
  return { id, at: row.path, paths: Array.isArray(paths) ? (paths as StoredPath[]) : [] };
}

/**
 * What `select` reads from the mirror. It must be plain JSON: two readings that serialise the
 * same are one, and the component keeps the first and doesn't re-render.
 */
function useSelected<T>(select: (mirror: Mirror) => T): T {
  const mirror = useMirror();
  const last = useRef<{ key: string | undefined; value: T } | null>(null);
  return useSyncExternalStore(mirror.subscribe, () => {
    const value = select(mirror);
    const key = JSON.stringify(value);
    if (!last.current || last.current.key !== key) last.current = { key, value };
    return last.current.value;
  });
}

/** Moves with every change to the document: for what must be asked again after any edit. */
export function useDocumentVersion(): number {
  const mirror = useMirror();
  return useSyncExternalStore(mirror.subscribe, () => mirror.seq * 1e6 + mirror.generation);
}

/** The values and references a row of the scene panel shows or acts on. */
const SHOWN_VALUES = ['name', 'visible', 'booklet'];
const SHOWN_REFS = ['source', 'map', 'base'];

const pick = <T>(from: Record<string, T> | undefined, keys: string[]): Record<string, T> =>
  Object.fromEntries(Object.entries(from ?? {}).filter(([k]) => keys.includes(k)));

/** A row cut down to what the scene panel reads, so nothing else can be read stale from it. */
function shown(row: DocRow | undefined): TreeRow | undefined {
  if (!row) return undefined;
  const { id, path, type, values, refs } = row;
  return { id, path, type, values: pick(values, SHOWN_VALUES), refs: pick(refs, SHOWN_REFS) };
}

/** The node with this id, as the scene panel shows it. */
export function useShownRow(id: string | null | undefined): TreeRow | undefined {
  return useSelected((m) => (id ? shown(m.node(id)) : undefined));
}

/** The node at this path, as the scene panel shows it. */
export function useShownRowAt(path: string): TreeRow | undefined {
  return useSelected((m) => shown(m.nodeAt(path)));
}

const NONE: readonly string[] = Object.freeze([]);

/** The ids in the node's named order: the same array until the ids change. */
export function useOrder(id: string | null | undefined, order: string): readonly string[] {
  return useSelected((m) => (id ? m.node(id)?.orders?.[order] : undefined) ?? NONE);
}

/**
 * A map's layers as the panel lists them, top first: each its own or a base's, and a base's
 * perhaps hidden by this view.
 */
export function useMapLayers(id: string | null): { id: string; base: boolean; hidden: boolean }[] {
  return useSelected((m) => {
    const map = id ? m.node(id) : undefined;
    if (!map) return [];
    const own = new Set(map.orders?.layers ?? []);
    const drawn = new Set(mapStack(m, map));
    return [...mapListed(m, map)]
      .reverse()
      .map((layer) => ({ id: layer, base: !own.has(layer), hidden: !drawn.has(layer) }));
  });
}

/** `useOrder` for the node at a path. */
export function useOrderAt(path: string, order: string): readonly string[] {
  return useSelected((m) => m.nodeAt(path)?.orders?.[order] ?? NONE);
}

/** The maps on no page, in `maps` order (epic 32): what a page can take. */
export function useFreeMaps(maps: readonly string[]): readonly TreeRow[] {
  return useSelected((m) => {
    const pages = m.nodeAt(PAGES_PATH)?.orders?.pages ?? [];
    const free = mapsOffPages(
      maps,
      pages.map((id) => m.node(id)),
    );
    return free.map((id) => shown(m.node(id))).filter((r): r is TreeRow => r !== undefined);
  });
}

/** The Hatching section's rows: a hatch's source can change without the layer list changing. */
export function useHatchingRows(
  layerIds: readonly string[],
  mode: HatchingMode,
  folded: ReadonlySet<string>,
): HatchingRow[] {
  return useSelected((m) => hatchingRows(layerIds, (id) => m.node(id), mode, folded));
}

/** A setting of one's own: one the campaign holds that isn't locked. */
export interface OwnSetting {
  id: string;
  name: string;
}

/** The campaign's own settings, by name: what the Setting menu lists above the built-ins. */
export function useOwnSettings(): OwnSetting[] {
  return useSelected((m) => {
    const all = (m.projection as { settings?: object } | null | undefined)?.settings;
    return Object.keys(all ?? {})
      .flatMap((id) => {
        const name = m.node(id)?.values?.name;
        return settingFacts(m, id)?.locked === false && typeof name === 'string'
          ? [{ id, name }]
          : [];
      })
      .sort((a, b) => a.name.localeCompare(b.name));
  });
}
