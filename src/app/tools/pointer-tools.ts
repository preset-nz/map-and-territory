// What the active tool does with a pointer on the paper. Paint, erase and fill work on the
// selected freeform layer; the other tools arrive with their layers.
import { useMirror } from '@preset.nz/pom';
import { useCallback, useEffect, useRef } from 'react';
import { anchorOf, ICON_SIDE, markerUnit, type PlacedLocation } from '@/layers/adapters/locations';
import { floodFill } from '@/lib/flood-fill';
import type { SceneFrame } from '@/render/types';
import type { OnPointer } from '../canvas-host';
import { useChannel } from '../document';
import { type DocRows, outlineLayer } from '../mirror';
import { gridOf, hitTest, type PointerHit } from '../scene/pointer';
import { activeMapId, isForeign, ownLayer, selection } from '../selection';
import { brush, brushIn } from './brush';
import { click, cornerAt, openPath, outlineDraft, type StoredPath } from './outline';
import { createStroke, type Stroke, type StrokeCommand } from './stroke';
import { tools } from './tools';

/** The selected layer's path and kind, when Paint, Erase and Fill can act on it. */
function brushTarget(
  mirror: Pick<DocRows, 'node'>,
): { at: string; kind: 'freeform' | 'hatch' } | null {
  const id = ownLayer(selection.get(), mirror as DocRows);
  const row = id ? mirror.node(id) : undefined;
  return row && (row.type === 'freeform' || row.type === 'hatch')
    ? { at: row.path, kind: row.type }
    : null;
}

/**
 * The command a Paint or Erase stroke sends on a layer of this kind (epic 35 story 6): on a
 * freeform layer it paints and erases hexes; on a hatch layer Paint puts hexes back into the
 * hatching and Erase takes them out. The same two tools, the same keys.
 */
export function strokeCommand(
  tool: 'paint' | 'erase',
  kind: 'freeform' | 'hatch',
): { command: StrokeCommand; label: string } {
  if (kind === 'hatch') {
    return tool === 'paint'
      ? { command: 'hatch.include', label: 'Paint Hatch' }
      : { command: 'hatch.exclude', label: 'Erase Hatch' };
  }
  return tool === 'paint'
    ? { command: 'freeform.paint', label: 'Paint' }
    : { command: 'freeform.erase', label: 'Erase' };
}

/** The fill region from a hex: same-terrain neighbours, never off the paper, at most 5000. */
export function fillRegion(
  zoomed: SceneFrame,
  layerId: string,
  from: { q: number; r: number },
): { q: number; r: number }[] {
  // the paper is judged whole, whatever the view shows
  const frame = { ...zoomed, camera: { x: 0, y: 0, zoom: 1 } };
  const layer = frame.layers.find((l) => l.id === layerId);
  const cells = ((layer?.state as { cells?: Record<string, CellTerrain> })?.cells ?? {}) as Record<
    string,
    CellTerrain
  >;
  const OFF = '\u0000off-paper';
  const onPaper = (q: number, r: number) => {
    // a hex is on the paper when the pointer at its centre would hit it
    const probe = hexCentre(frame, q, r);
    return probe !== null && hitTest(frame, probe.x, probe.y)?.hex !== null;
  };
  const result = floodFill({
    origin: from,
    mode: 'same-value',
    maxCells: 5000,
    // hexes that draw as one terrain are one region, however old their records are
    getCellValue: ({ q, r }) => {
      if (!onPaper(q, r)) return OFF;
      const cell = cells[`${q},${r}`];
      return cell && (resolveTerrain(frame.palette, cell)?.id ?? cell.terrainId);
    },
  });
  return result.cells;
}

import { toPoint } from '@/lib/hex/layout';
import { type CellTerrain, resolveTerrain } from '@/palettes/terrain-fill';
import { paperView } from '@/render/geometry';

/** A hex centre in canvas pixels at zoom 1, or null with no grid. */
function hexCentre(frame: SceneFrame, q: number, r: number): { x: number; y: number } | null {
  const grid = gridOf(frame);
  if (!grid) return null;
  const { rect, size, fit } = paperView(frame.size, frame.paper.size);
  const c = toPoint({ q, r }, { ...grid, origin: { x: size.w / 2, y: size.h / 2 } });
  // paper px to canvas px: the fit, from the paper's corner
  const x = rect.x + c.x * fit;
  const y = rect.y + c.y * fit;
  return x < rect.x || y < rect.y || x > rect.x + rect.w || y > rect.y + rect.h ? null : { x, y };
}

/**
 * Where the location tool adds (epic 28): the selected locations layer, the layer of the
 * selected location, else the topmost locations layer on the active map.
 */
export function locationsTarget(
  rows: Pick<DocRows, 'node'>,
  selected: ReturnType<typeof selection.get>,
  mapId: string | null,
): string | null {
  if (selected.kind === 'layer' && !isForeign(rows as DocRows, selected.id, mapId)) {
    const row = rows.node(selected.id);
    if (row?.type === 'locations') return row.path;
    const parent = row?.parent ? rows.node(row.parent) : undefined;
    if (row?.type === 'location' && parent?.type === 'locations') return parent.path;
  }
  const map = mapId ? rows.node(mapId) : undefined;
  for (const id of [...(map?.orders?.layers ?? [])].reverse()) {
    const row = rows.node(id);
    if (row?.type === 'locations') return row.path;
  }
  return null;
}

/** The place whose icon covers `point` (paper px): an icon can be bigger than its hex. */
function iconAt(frame: SceneFrame, point: { x: number; y: number }): string | null {
  const grid = gridOf(frame);
  if (!grid) return null;
  const layout = layoutOf(frame, grid);
  for (const layer of [...frame.layers].reverse()) {
    if (layer.type !== 'locations' || !layer.visible) continue;
    const state = layer.state as { locations?: PlacedLocation[]; size?: number };
    for (const p of [...(state.locations ?? [])].reverse()) {
      if (!p.icon || p.hexes.length === 0) continue;
      const half = (markerUnit(grid.size, state.size ?? 1, p.size) * ICON_SIDE) / 2;
      const c = anchorOf(p.hexes, layout);
      if (Math.abs(point.x - c.x) <= half && Math.abs(point.y - c.y) <= half) return p.id;
    }
  }
  return null;
}

/**
 * The place under the pointer, from the frame it hit: the one whose icon covers `point`, else
 * the one drawn on hex `(q, r)`, topmost first.
 */
export function locationAt(
  frame: SceneFrame,
  hex: { q: number; r: number },
  point?: { x: number; y: number },
): string | null {
  const onIcon = point ? iconAt(frame, point) : null;
  if (onIcon) return onIcon;
  for (const layer of [...frame.layers].reverse()) {
    if (layer.type !== 'locations' || !layer.visible) continue;
    const places = (layer.state as { locations?: PlacedLocation[] }).locations ?? [];
    for (const p of [...places].reverse()) {
      if (p.hexes.some((h) => h.q === hex.q && h.r === hex.r)) return p.id;
    }
  }
  return null;
}

/** The selected place's path, which a shift-click grows or shrinks; null with none selected. */
export function reshapeTarget(
  rows: Pick<DocRows, 'node'>,
  selected: ReturnType<typeof selection.get>,
): string | null {
  const id = ownLayer(selected, rows as DocRows);
  const row = id ? rows.node(id) : undefined;
  return row?.type === 'location' ? row.path : null;
}

/** The path of the node of `type` a command added, from its commit. */
export function addedPath(ran: unknown, type: string): string | null {
  const changes = (ran as { committed?: { changes?: unknown[] } })?.committed?.changes ?? [];
  for (const c of changes as { change?: string; type?: string; path?: string }[]) {
    if (c.change === 'added' && c.type === type && c.path) return c.path;
  }
  return null;
}

/** An outline tool event: hover shows the corner a click would take; a click extends the path. */
function outlineEvent(
  kind: 'down' | 'move',
  hit: PointerHit | null,
  frame: SceneFrame,
  target: NonNullable<ReturnType<typeof outlineLayer>>,
  run: (paths: StoredPath[]) => void,
) {
  const grid = gridOf(frame);
  const corner = hit && grid ? cornerAt(hit.point, layoutOf(frame, grid)) : null;
  if (kind === 'move') {
    outlineDraft.hover(target.id, corner);
    return;
  }
  if (!corner || !grid) return;
  const { paths } = target;
  const draft = outlineDraft.get();
  const step = click(paths, openPath(paths, draft, target.id), corner, layoutOf(frame, grid));
  if (!step) return;
  outlineDraft.set({ layerId: target.id, active: step.active, hover: null });
  if (step.paths !== paths) run(step.paths);
}

function layoutOf(frame: SceneFrame, grid: NonNullable<ReturnType<typeof gridOf>>) {
  const { size } = paperView(frame.size, frame.paper.size);
  return { ...grid, origin: { x: size.w / 2, y: size.h / 2 } };
}

export function useToolPointer(): OnPointer {
  const mirror = useMirror();
  const channel = useChannel();
  const stroke = useRef<Stroke | null>(null);
  // a place being dragged: one undo step from pointer-down to pointer-up; the hex under the
  // pointer at the last step
  const drag = useRef<{
    token: Promise<number>;
    at: string;
    q: number;
    r: number;
  } | null>(null);

  // leaving the outline tool drops its preview
  useEffect(
    () =>
      tools.subscribe(() => {
        if (tools.get() !== 'outline') outlineDraft.reset();
      }),
    [],
  );

  /**
   * The Select tool and the location tools (epic 28). Select picks a place; Add puts one on
   * a hex, and with a place selected a shift-click grows it into a hex or shrinks it out of
   * one; Move drags a place, one undo step; Delete takes the place clicked.
   */
  const locationEvent = useCallback(
    (
      tool: ReturnType<typeof tools.get>,
      kind: 'down' | 'move',
      hit: PointerHit | null,
      frame: SceneFrame,
      e: { button: number; shiftKey: boolean },
    ) => {
      if (!hit?.hex) return;
      const { q, r } = hit.hex;
      const fail = (err: unknown) => console.error('[location]', err);
      const moving = drag.current;
      if (kind === 'move') {
        if (!moving || (moving.q === q && moving.r === r)) return;
        // drag a place to another hex: every step is in the one gesture
        drag.current = { ...moving, q, r };
        channel
          .run('locations.move', { at: moving.at, dq: q - moving.q, dr: r - moving.r })
          .catch(fail);
        return;
      }
      if (e.button !== 0) return;
      if (tool === 'location' && e.shiftKey) {
        const at = reshapeTarget(mirror, selection.get());
        if (at) channel.run('locations.hex', { at, q, r }).catch(fail);
        return;
      }
      const placed = locationAt(frame, hit.hex, hit.point);
      const row = placed ? mirror.node(placed) : undefined;
      if (placed && row?.path) {
        const mapId = activeMapId(selection.get(), mirror);
        if (isForeign(mirror, placed, mapId)) {
          // a base's place, seen from a view: it can be picked, not changed
          selection.selectLayer(placed, mapId ?? undefined);
          return;
        }
        if (tool === 'location-delete') {
          channel.run('edit.delete', { at: row.path }).catch(fail);
          if (selection.get().kind === 'layer' && (selection.get() as { id: string }).id === placed)
            selection.clear();
          return;
        }
        // Select, Add and Move pick a place up; only Move drags it
        selection.selectLayer(placed);
        if (tool !== 'location-move') return;
        drag.current = { token: channel.begin('Move Location'), at: row.path, q, r };
        return;
      }
      if (tool !== 'location') return;
      const mapId = activeMapId(selection.get(), mirror);
      const at = locationsTarget(mirror, selection.get(), mapId);
      const map = mapId ? mirror.node(mapId)?.path : undefined;
      // with no locations layer on the map, the first click makes one (its own undo step)
      const ready: Promise<string | null> = at
        ? Promise.resolve(at)
        : map
          ? channel
              .run('node.add', { parent: map, type: 'locations' })
              .then((ran) => addedPath(ran, 'locations'))
          : Promise.resolve(null);
      ready
        .then((layer) => (layer ? channel.run('locations.add', { at: layer, q, r }) : null))
        .catch(fail);
    },
    [mirror, channel],
  );

  return useCallback<OnPointer>(
    (kind, hit, frame, e) => {
      const tool = tools.get();
      if (kind === 'up' || kind === 'cancel') {
        stroke.current?.end();
        stroke.current = null;
        if (drag.current) {
          const { token } = drag.current;
          drag.current = null;
          token.then((t) => channel.end(t)).catch((err) => console.error('[location]', err));
        }
        return;
      }
      if (tool === 'outline') {
        const id = ownLayer(selection.get(), mirror);
        const target = id ? outlineLayer(mirror, id) : null;
        if (!target || (kind !== 'down' && kind !== 'move')) return;
        if (kind === 'down' && e.button !== 0) return;
        outlineEvent(kind, hit, frame, target, (paths) =>
          channel
            .run('outline.draw', { at: target.at, paths })
            .catch((err) => console.error('[outline]', err)),
        );
        return;
      }
      if (tool === 'select' || tool.startsWith('location')) {
        locationEvent(tool, kind, hit, frame, e);
        return;
      }
      if (tool !== 'paint' && tool !== 'erase' && tool !== 'fill') return;
      const target = brushTarget(mirror);
      if (!target) return;
      const { at } = target;
      const hex = hit?.hex;

      if (tool === 'fill') {
        // a hatch layer has no terrain to flood: Fill does nothing there
        if (kind !== 'down' || !hex || target.kind !== 'freeform') return;
        const s = selection.get();
        const layerId = s.kind === 'layer' ? s.id : '';
        const region = fillRegion(frame, layerId, hex);
        if (region.length === 0) return;
        const terrainId = brushIn(frame.palette.terrains, brush.picked());
        channel
          .run('freeform.fill', { at, cells: region.map((c) => ({ ...c, terrainId })) })
          .catch((err) => console.error('[fill]', err));
        return;
      }

      if (kind === 'down') {
        if (e.button !== 0) return;
        stroke.current = createStroke({
          channel,
          at,
          ...strokeCommand(tool, target.kind),
        });
      }
      if (!stroke.current || !hex) return;
      stroke.current.add(
        tool === 'paint' && target.kind === 'freeform'
          ? { ...hex, terrainId: brushIn(frame.palette.terrains, brush.picked()) ?? undefined }
          : hex,
      );
    },
    [mirror, channel, locationEvent],
  );
}
