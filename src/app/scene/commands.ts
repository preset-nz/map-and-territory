// The scene's menu commands, bound to the selection. Rust declares them (src-tauri/src/menu.rs)
// and forwards them here because only the webview knows what is selected.
import type { Binding } from '@preset.nz/app-kit/core';
import { useMirror } from '@preset.nz/pom';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { useChannel, useRun } from '../document';
import {
  ADD_LAYERS,
  ANCHORS,
  COAST_ADD,
  HATCH_ADD,
  HATCH_DISCONNECT,
  isFurniture,
  type KindSchema,
  kindTitle,
  NAMED_IN_MENU,
  TERRAIN_EDGE_ADD,
} from '../kinds';
import { type DocRows, useDocumentVersion } from '../mirror';
import { activeMapId, type Selected, selection } from '../selection';
import { CAMPAIGN_PATH } from './frame';
import { dropOrderChordRepeats } from './key-repeat';
import { isBooklet } from './tree';

type Rows = DocRows & { readonly schema: KindSchema };

export interface SceneCommandState {
  /** The selected node's path and title, when something deletable or duplicable is selected. */
  target: { path: string; title: string; anchor: boolean } | null;
  /** The active map's path: where an added layer goes. */
  mapPath: string | null;
  /**
   * The selected layer's path, when a layer is selected: an added layer goes above it. Null for
   * the grid, since nothing goes above it: the layer then lands just below it, at the map's top.
   * Null for furniture too, which isn't in `layers`.
   */
  layerPath: string | null;
  canMove: { forward: boolean; backward: boolean };
}

/** What the selection allows, read from the document rows. Pure, for tests. */
export function sceneCommandState(selected: Selected, rows: Rows): SceneCommandState {
  const mapId = activeMapId(selected, rows);
  const map = mapId ? rows.node(mapId) : undefined;
  const id =
    selected.kind === 'map' || selected.kind === 'layer' || selected.kind === 'page'
      ? selected.id
      : null;
  const row = id ? rows.node(id) : undefined;
  const anchor = row ? ANCHORS.has(row.type) : false;
  const isLayer = selected.kind === 'layer' && row !== undefined;

  let forward = false;
  let backward = false;
  if (isLayer && !anchor && map) {
    const layers = map.orders?.layers ?? [];
    const i = layers.indexOf(row.id);
    // index 0 is the paper and the last is the grid: a layer moves only between them
    forward = i >= 1 && i < layers.length - 2;
    backward = i > 1;
  }
  const title = row && NAMED_IN_MENU.has(row.type) ? kindTitle(rows.schema, row.type) : 'Layer';
  return {
    target: row ? { path: row.path, title, anchor } : null,
    mapPath: map?.path ?? null,
    layerPath:
      isLayer && row.type !== 'hexgrid' && !isFurniture(rows.schema, row.type) ? row.path : null,
    canMove: { forward, backward },
  };
}

/**
 * Whether Rust lets command `id` run with `payload`: its enabled closure, asked again when the
 * payload or the document changes. Off while it is unanswered, and for a null payload (nothing to
 * ask about). The rule stays in Rust; the webview only reads the answer.
 */
export function useCommandEnabled(id: string, payload: unknown | null): boolean {
  const channel = useChannel();
  const version = useDocumentVersion();
  const key = JSON.stringify(payload);
  const [enabled, setEnabled] = useState(false);
  useEffect(() => {
    void version;
    if (key === 'null') {
      setEnabled(false);
      return;
    }
    let cancelled = false;
    channel
      .commands(JSON.parse(key))
      .then((states) => {
        if (!cancelled) setEnabled(states.find((s) => s.id === id)?.enabled ?? false);
      })
      .catch(() => {
        if (!cancelled) setEnabled(false);
      });
    return () => {
      cancelled = true;
    };
  }, [channel, id, key, version]);
  return enabled;
}

/**
 * Delete, for the menu's Edit ▸ Delete and the scene panel's context menu: the selection goes
 * with the node.
 */
export function useDelete(): (at: string) => void {
  const run = useRun();
  return useCallback(
    (at: string) => {
      run('edit.delete', { at });
      selection.clear();
    },
    [run],
  );
}

/** The bindings for Edit's Duplicate and Delete, the Layer menu and the moves. */
export function useSceneBindings(): Record<string, Binding> {
  const mirror = useMirror();
  const run = useRun();
  const remove = useDelete();
  useEffect(() => dropOrderChordRepeats(), []);
  // A fresh state object each read would loop; read the inputs, derive in useMemo.
  const selected = selection.use();
  const version = useDocumentVersion();
  const layerPath = useMemo(() => {
    void version;
    return sceneCommandState(selected, mirror).layerPath;
  }, [selected, version, mirror]);
  const hatchEnabled = useCommandEnabled(HATCH_ADD.runs, layerPath ? { at: layerPath } : null);
  const coastEnabled = useCommandEnabled(COAST_ADD.runs, layerPath ? { at: layerPath } : null);
  const edgeEnabled = useCommandEnabled(
    TERRAIN_EDGE_ADD.runs,
    layerPath ? { at: layerPath } : null,
  );
  // enabled by Rust: the selected layer is a hatch layer whose source resolves
  const disconnectEnabled = useCommandEnabled(
    HATCH_DISCONNECT.runs,
    layerPath ? { at: layerPath } : null,
  );
  return useMemo(() => {
    void version;
    const s = sceneCommandState(selected, mirror);
    const at = s.target?.path;
    const editable = s.target !== null && !s.target.anchor;
    // furniture always lands on top of the map's `furniture`, whatever is selected
    const add = (type: string) => () => {
      if (!s.mapPath) return;
      const above = isFurniture(mirror.schema, type) ? undefined : (s.layerPath ?? undefined);
      run('node.add', { parent: s.mapPath, type, ...(above ? { above } : {}) });
    };
    const move = (id: string, can: boolean): Binding => ({
      enabled: can,
      run: () => at && run(id, { at }),
    });
    return {
      'edit.duplicate': {
        label: editable ? `Duplicate ${s.target?.title}` : 'Duplicate',
        enabled: editable,
        run: () => at && run('edit.duplicate', { at }),
      },
      'edit.delete': {
        label: editable ? `Delete ${s.target?.title}` : 'Delete',
        enabled: editable,
        run: () => at && remove(at),
      },
      'pages.add': {
        enabled: isBooklet(mirror.nodeAt(CAMPAIGN_PATH)),
        run: () => run('pages.add', {}),
      },
      ...Object.fromEntries(
        ADD_LAYERS.map((a) => [a.command, { enabled: s.mapPath !== null, run: add(a.kind) }]),
      ),
      // enabled by Rust (`hatch.add`'s enabled closure): a freeform layer is selected
      [HATCH_ADD.command]: {
        enabled: hatchEnabled,
        run: () => s.layerPath && run(HATCH_ADD.runs, { at: s.layerPath }),
      },
      // enabled by Rust (`coast.add`): a freeform layer is selected
      [COAST_ADD.command]: {
        enabled: coastEnabled,
        run: () => s.layerPath && run(COAST_ADD.runs, { at: s.layerPath }),
      },
      [TERRAIN_EDGE_ADD.command]: {
        enabled: edgeEnabled,
        run: () => s.layerPath && run(TERRAIN_EDGE_ADD.runs, { at: s.layerPath }),
      },
      [HATCH_DISCONNECT.command]: {
        enabled: disconnectEnabled,
        run: () => s.layerPath && run(HATCH_DISCONNECT.runs, { at: s.layerPath }),
      },
      'edit.move-earlier': move('edit.move-earlier', s.canMove.forward),
      'edit.move-later': move('edit.move-later', s.canMove.backward),
      'edit.move-to-front': move('edit.move-to-front', s.canMove.forward),
      'edit.move-to-back': move('edit.move-to-back', s.canMove.backward),
    };
  }, [
    selected,
    version,
    mirror,
    run,
    remove,
    hatchEnabled,
    coastEnabled,
    edgeEnabled,
    disconnectEnabled,
  ]);
}
