// What is selected in the scene: interaction state, kept out of the document
// (guidance design/interaction-state.md). Undo and redo leave it alone, and a selection whose
// target is gone reads as nothing selected.
import { createSelection } from '@preset.nz/app-kit/core';
import { useMirror } from '@preset.nz/pom';
import { useSyncExternalStore } from 'react';
import type { DocRow } from './mirror';
import { CAMPAIGN_PATH, type FrameRow, MAPS_PATH, type RowSource } from './scene/frame';
import { isBooklet } from './scene/tree';

export type Selected =
  | { kind: 'none' }
  | { kind: 'campaign' }
  | { kind: 'map'; id: string }
  /** `view`: the view a base map's layer was picked in, which stays the open map. */
  | { kind: 'layer'; id: string; view?: string }
  /** A booklet's page (epic 32); its map is the one drawn. */
  | { kind: 'page'; id: string };

const NONE: Selected = { kind: 'none' };
const store = createSelection<Selected>(NONE);

export const selection = {
  get: store.get,
  use: store.use,
  subscribe: store.subscribe,
  clear: store.clear,
  selectCampaign: () => store.select({ kind: 'campaign' }),
  selectMap: (id: string) => store.select({ kind: 'map', id }),
  selectLayer: (id: string, view?: string) =>
    store.select(view ? { kind: 'layer', id, view } : { kind: 'layer', id }),
  selectPage: (id: string) => store.select({ kind: 'page', id }),
};

/** A row with its parent's id, where the source knows it (a pom `Row` does). */
type Linked = FrameRow & Pick<DocRow, 'parent'>;

/** The map a node is in: a layer's parent, or a place's layer's parent. */
export function owningMapId(rows: RowSource, id: string): string | null {
  const linked = (at: string): Linked | undefined => rows.node(at);
  let node = linked(id);
  for (let up = 0; node && up < 3; up++) {
    const parent = node.parent ? linked(node.parent) : undefined;
    if (parent?.type === 'map') return node.parent ?? null;
    node = parent;
  }
  return null;
}

/**
 * Whether the node is another map's, seen from the open map: a base map's layer or place in a
 * view, which nothing done on the view may edit.
 */
export function isForeign(rows: RowSource, id: string, mapId: string | null): boolean {
  const owner = owningMapId(rows, id);
  return owner !== null && mapId !== null && owner !== mapId;
}

/** The selected layer or place, when it is the open map's own: what tools and commands act on. */
export function ownLayer(selected: Selected, rows: RowSource): string | null {
  if (selected.kind !== 'layer') return null;
  return isForeign(rows, selected.id, activeMapId(selected, rows)) ? null : selected.id;
}

/**
 * The map that is drawn: the selected map, a selected page's map, or the selected layer's map
 * (the view it was picked in); otherwise the first map in `maps` order. A booklet's page with
 * no map draws none. A selection whose node has gone falls through to
 * the first map.
 */
export function activeMapId(selected: Selected, rows: RowSource): string | null {
  if (isBlankPage(selected, rows)) return null;
  if (selected.kind === 'map' && rows.node(selected.id)) return selected.id;
  if (selected.kind === 'page') {
    const map = rows.node(selected.id)?.refs?.map?.node;
    if (map && rows.node(map)) return map;
  }
  if (selected.kind === 'layer') {
    if (selected.view && rows.node(selected.view)) return selected.view;
    const map = owningMapId(rows, selected.id);
    if (map) return map;
  }
  return rows.nodeAt(MAPS_PATH)?.orders?.maps?.[0] ?? null;
}

/** Whether the selection is a booklet's page with no map on it. */
export function isBlankPage(selected: Selected, rows: RowSource): boolean {
  if (selected.kind !== 'page' || !isBooklet(rows.nodeAt(CAMPAIGN_PATH))) return false;
  const page = rows.node(selected.id);
  if (!page) return false;
  const map = page.refs?.map?.node;
  return !map || !rows.node(map);
}

/** [`isBlankPage`], kept current. */
export function useBlankPage(): boolean {
  const mirror = useMirror();
  const subscribe = (f: () => void) => {
    const a = mirror.subscribe(f);
    const b = selection.subscribe(f);
    return () => {
      a();
      b();
    };
  };
  return useSyncExternalStore(subscribe, () => isBlankPage(selection.get(), mirror));
}

/** The active map, kept current as the selection or the document changes. */
export function useActiveMapId(): string | null {
  const mirror = useMirror();
  const subscribe = (f: () => void) => {
    const a = mirror.subscribe(f);
    const b = selection.subscribe(f);
    return () => {
      a();
      b();
    };
  };
  return useSyncExternalStore(subscribe, () => activeMapId(selection.get(), mirror));
}
