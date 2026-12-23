// The setting strip under the inspector (epic 30): every terrain of the setting the active map
// draws with as a large swatch, the brush's terrain marked, and the setting's other colours in
// a row below. Names and types show on hover. Clicking a swatch also opens its editor under them
// (`setting-editor.tsx`), and a lock marks a built-in's copy. Colour and terrain are picked here,
// never in the toolbar (Georg, 2026-10-28).
import { useMirror } from '@preset.nz/pom';
import { cn, Icons } from '@preset.nz/ux-kit';
import { useState } from 'react';
import { useChannel } from '../document';
import { useFooterFloor } from '../frame';
import { useDocumentVersion } from '../mirror';
import {
  mapPaletteName,
  mapRoles,
  mapTerrains,
  mapTheme,
  type RowSource,
  settingFacts,
  type TerrainSwatch,
} from '../scene/frame';
import { ownLayer, type Selected, selection, useActiveMapId } from '../selection';
import { brush, brushIn } from '../tools/brush';
import { MakeItOurs, SettingEditor } from './setting-editor';

/** Room for an editor under the swatches: a terrain's four fields, or a colour alone. */
const TERRAIN_HEIGHT = 520;
const ROLE_HEIGHT = 340;

/**
 * The hex noise layer the strip picks for, when one is selected: its path and the swatch it
 * paints (the one its `terrain` names, else the setting's first). Otherwise the strip sets the
 * brush.
 */
export function noiseTarget(
  selected: Selected,
  rows: RowSource,
  swatches: TerrainSwatch[],
): { path: string; id: string | null } | null {
  const layer = ownLayer(selected, rows);
  const row = layer ? rows.node(layer) : undefined;
  if (row?.type !== 'hex-noise' || !row.path) return null;
  const own = swatches.find((s) => s.id === row.values?.terrain);
  return { path: row.path, id: (own ?? swatches[0])?.id ?? null };
}

/** A terrain's hover text: its name, its type, then its traits. */
export const describeTerrain = (s: TerrainSwatch) =>
  [s.name, s.baseType.replace(/^./, (c) => c.toUpperCase()), ...s.traits]
    .filter((x, i, all) => all.indexOf(x) === i)
    .join(' · ');

export function PaletteStrip() {
  const mirror = useMirror();
  const mapId = useActiveMapId();
  const picked = brush.use();
  const selected = selection.use();
  const channel = useChannel();
  useDocumentVersion();
  /** The swatch whose editor is open, in the setting it was opened from. */
  const [open, setOpen] = useState<{ theme: string; slot: string } | null>(null);
  const theme = mapId ? mapTheme(mirror, mapId) : undefined;
  const facts = theme ? settingFacts(mirror, theme.id) : undefined;
  // another map or setting, or an undo that took the copy away, closes the editor
  const editing = open && theme && open.theme === theme.id && facts?.uses[open.slot] ? open : null;
  useFooterFloor(
    editing !== null,
    editing?.slot.startsWith('role:') ? ROLE_HEIGHT : TERRAIN_HEIGHT,
  );
  if (!mapId) return null;
  const edit = (slot: string) => theme && setOpen({ theme: theme.id, slot });
  const swatches = mapTerrains(mirror, mapId);
  const roles = mapRoles(mirror, mapId);
  const name = mapPaletteName(mirror, mapId) ?? 'Default';
  const noise = noiseTarget(selected, mirror, swatches);
  const current = noise ? noise.id : brushIn(swatches, picked);
  const pick = (s: TerrainSwatch) => {
    if (!noise) return brush.set(s);
    // named "Set Terrain" by rhizome, from the value's label
    channel
      .run('value.set', { at: noise.path, key: 'terrain', value: s.id })
      .catch((e) => console.error('[palette-strip] value.set refused', e));
  };
  return (
    <section aria-label="Setting" className="px-3 py-2">
      <header className="mb-2 flex min-h-6 items-center gap-1.5">
        <h2 className="truncate text-xs text-muted-foreground">{name}</h2>
        {facts?.locked && (
          <span role="img" aria-label="Built in" title="Built in" className="shrink-0">
            <Icons.Lock className="size-3.5 text-muted-foreground" />
          </span>
        )}
        {facts?.locked && !editing && <MakeItOurs mapId={mapId} className="ml-auto" />}
      </header>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(2.5rem,1fr))] gap-1.5">
        {swatches.map((s) => (
          <button
            key={s.id}
            type="button"
            aria-pressed={current === s.id}
            aria-label={describeTerrain(s)}
            title={describeTerrain(s)}
            onClick={() => {
              pick(s);
              edit(`terrain:${s.id}`);
            }}
            style={{ backgroundColor: s.fill }}
            className={cn(
              'aspect-square rounded-sm ring-1 ring-border',
              current === s.id && 'ring-2 ring-primary ring-offset-2 ring-offset-sidebar',
            )}
          />
        ))}
      </div>
      {roles.length > 0 && (
        <ul
          aria-label="Colours"
          className="mt-2 flex flex-wrap gap-1.5 border-sidebar-border border-t pt-2"
        >
          {roles.map((r) => (
            <li key={r.key} className="flex">
              <button
                type="button"
                aria-label={r.label}
                aria-pressed={editing?.slot === `role:${r.key}`}
                title={r.label}
                onClick={() => edit(`role:${r.key}`)}
                style={{ backgroundColor: r.fill }}
                className={cn(
                  'size-5 rounded-xs ring-1 ring-border',
                  // not the brush's ring: opening a colour picks no brush
                  editing?.slot === `role:${r.key}` &&
                    'ring-2 ring-foreground ring-offset-2 ring-offset-sidebar',
                )}
              />
            </li>
          ))}
        </ul>
      )}
      {editing && theme?.path && facts && (
        <SettingEditor
          key={`${theme.id} ${editing.slot}`}
          mapId={mapId}
          theme={{ id: theme.id, path: theme.path }}
          slot={editing.slot}
          onClose={() => setOpen(null)}
        />
      )}
    </section>
  );
}
