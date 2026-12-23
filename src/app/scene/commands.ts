// The scene's menu commands, bound to the selection. Rust declares them (src-tauri/src/menu.rs)
// and forwards them here because only the webview knows what is selected.
import type { Binding } from '@preset.nz/app-kit/core';
import { useMirror } from '@preset.nz/pom';
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { useChannel, useRun } from '../document';
import { activeMapId, type Selected, selection } from '../selection';
import { CAMPAIGN_PATH, type RowSource } from './frame';
import { dropOrderChordRepeats } from './key-repeat';
import { FURNITURE_KINDS, isBooklet, type TreeRow } from './tree';

type Rows = { node(id: string): (TreeRow & { parent?: string | null }) | undefined } & RowSource;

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

const ANCHORS = new Set(['paper', 'hexgrid']);
const KIND_TITLE: Record<string, string> = {
  map: 'Map',
  page: 'Page',
  campaign: 'Campaign',
  title: 'Title',
  compass: 'Compass',
};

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
  return {
    target: row ? { path: row.path, title: KIND_TITLE[row.type] ?? 'Layer', anchor } : null,
    mapPath: map?.path ?? null,
    layerPath:
      isLayer && row.type !== 'hexgrid' && !FURNITURE_KINDS.has(row.type) ? row.path : null,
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
  const mirror = useMirror();
  const version = useSyncExternalStore(
    mirror.subscribe,
    () => mirror.seq * 1e6 + mirror.generation,
  );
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

/** The bindings for Edit's Duplicate and Delete, the Layer menu and the moves. */
export function useSceneBindings(): Record<string, Binding> {
  const mirror = useMirror();
  const run = useRun();
  useEffect(() => dropOrderChordRepeats(), []);
  const subscribe = (f: () => void) => {
    const a = mirror.subscribe(f);
    const b = selection.subscribe(f);
    return () => {
      a();
      b();
    };
  };
  // A fresh state object each read would loop; read the inputs, derive in useMemo.
  const selected = useSyncExternalStore(subscribe, selection.get);
  const version = useSyncExternalStore(subscribe, () => mirror.seq * 1e6 + mirror.generation);
  const layerPath = useMemo(() => {
    void version;
    return sceneCommandState(selected, mirror as unknown as Rows).layerPath;
  }, [selected, version, mirror]);
  const hatchEnabled = useCommandEnabled('hatch.add', layerPath ? { at: layerPath } : null);
  // enabled by Rust: the selected layer is a hatch layer whose source resolves
  const disconnectEnabled = useCommandEnabled(
    'hatch.disconnect',
    layerPath ? { at: layerPath } : null,
  );
  return useMemo(() => {
    void version;
    const s = sceneCommandState(selected, mirror as unknown as Rows);
    const at = s.target?.path;
    const editable = s.target !== null && !s.target.anchor;
    const add = (type: string) => () => {
      if (s.mapPath) run('node.add', { parent: s.mapPath, type, above: s.layerPath ?? undefined });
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
        run: () => {
          if (!at) return;
          run('edit.delete', { at });
          selection.clear();
        },
      },
      'pages.add': {
        enabled: isBooklet(mirror.nodeAt(CAMPAIGN_PATH) as TreeRow | undefined),
        run: () => run('pages.add', {}),
      },
      'layer.add-hex-noise': { enabled: s.mapPath !== null, run: add('hex-noise') },
      'layer.add-freeform': { enabled: s.mapPath !== null, run: add('freeform') },
      'layer.add-outline': { enabled: s.mapPath !== null, run: add('outline') },
      'layer.add-image': { enabled: s.mapPath !== null, run: add('image') },
      'layer.add-locations': { enabled: s.mapPath !== null, run: add('locations') },
      // enabled by Rust (`hatch.add`'s enabled closure): a freeform layer is selected
      'layer.add-hatch': {
        enabled: hatchEnabled,
        run: () => s.layerPath && run('hatch.add', { at: s.layerPath }),
      },
      'layer.disconnect-hatch': {
        enabled: disconnectEnabled,
        run: () => s.layerPath && run('hatch.disconnect', { at: s.layerPath }),
      },
      // furniture always lands on top of the map's `furniture`, whatever is selected
      'layer.add-title': {
        enabled: s.mapPath !== null,
        run: () => s.mapPath && run('node.add', { parent: s.mapPath, type: 'title' }),
      },
      'layer.add-compass': {
        enabled: s.mapPath !== null,
        run: () => s.mapPath && run('node.add', { parent: s.mapPath, type: 'compass' }),
      },
      'edit.move-earlier': move('edit.move-earlier', s.canMove.forward),
      'edit.move-later': move('edit.move-later', s.canMove.backward),
      'edit.move-to-front': move('edit.move-to-front', s.canMove.forward),
      'edit.move-to-back': move('edit.move-to-back', s.canMove.backward),
    };
  }, [selected, version, mirror, run, hatchEnabled, disconnectEnabled]);
}
