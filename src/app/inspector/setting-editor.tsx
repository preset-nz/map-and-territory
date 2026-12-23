// The editor under the strip's swatches (epic 30, "Editing a setting"): a facets panel over one
// terrain or one of the setting's other colours, and Make It Ours for a built-in's copy. Which
// colours go together, what is locked and who follows come from the model; every change is one
// of its commands.

import {
  type FieldDef,
  PropertyPanel,
  registerBuiltinRenderers,
  registerScope,
  type Scope,
} from '@preset.nz/facets';
import { type Mirror, useMirror } from '@preset.nz/pom';
import {
  Button,
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  Icons,
  Input,
} from '@preset.nz/ux-kit';
import { type FormEvent, useRef, useState } from 'react';
import { useChannel } from '../document';
import { useDocumentVersion } from '../mirror';
import { cssColour } from '../scene/colour';
import { mapRoles, settingFacts } from '../scene/frame';
import { messageOf, parseColour } from './schema';

registerBuiltinRenderers();

const SCOPE = 'setting-slot';

/** A button that names a copy of the map's built-in setting and follows it. */
export function MakeItOurs({ mapId, className }: { mapId: string; className?: string }) {
  const mirror = useMirror();
  const channel = useChannel();
  const [open, setOpen] = useState(false);
  const [name, setName] = useState('');
  const [error, setError] = useState<string | null>(null);
  const show = (next: boolean) => {
    setOpen(next);
    setName('');
    setError(null);
  };
  const submit = (e: FormEvent) => {
    e.preventDefault();
    const at = mirror.node(mapId)?.path;
    if (!at || !name.trim()) return;
    channel.run('setting.make-ours', { at, name }).then(
      () => show(false),
      (err) => setError(messageOf(err)),
    );
  };
  return (
    <>
      <Button size="xs" variant="outline" className={className} onClick={() => show(true)}>
        Make It Ours
      </Button>
      <Dialog open={open} onOpenChange={show}>
        <DialogContent>
          <form onSubmit={submit} className="contents">
            <DialogHeader>
              <DialogTitle>Make It Ours</DialogTitle>
            </DialogHeader>
            <Input
              autoFocus
              aria-label="Name"
              placeholder="Name of your setting"
              value={name}
              onChange={(e) => {
                setName(e.target.value);
                setError(null);
              }}
            />
            {error && (
              <p role="alert" className="text-destructive text-xs">
                {error}
              </p>
            )}
            <DialogFooter>
              <Button type="button" variant="outline" onClick={() => show(false)}>
                Cancel
              </Button>
              <Button type="submit" disabled={!name.trim()}>
                Make It Ours
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
    </>
  );
}

interface TerrainShape {
  choice?: string[];
  optional?: TerrainShape;
}

interface Terrain {
  id: string;
  name?: string;
  baseType?: string;
  colour?: unknown;
  description?: string | null;
  inkOnDark?: boolean | null;
  symbol?: string | null;
}

/** What a terrain's `key` can be, from the `palette` kind's shape for its terrains. */
export function terrainChoices(
  mirror: Pick<Mirror, 'schema'>,
  key: 'baseType' | 'symbol',
): string[] {
  const value = mirror.schema.types
    .find((t) => t.name === 'palette')
    ?.values?.find((v) => v.key === 'terrains') as
    | { shape?: { list?: { record?: [string, TerrainShape][] } } }
    | undefined;
  const shape = value?.shape?.list?.record?.find(([k]) => k === key)?.[1];
  return shape?.choice ?? shape?.optional?.choice ?? [];
}

/** A symbol left to the terrain's type. */
const AUTO = 'auto';

const title = (s: string) => s.replace(/^./, (c) => c.toUpperCase());

/** The panel's fields: a terrain's own, or a role's colour alone. */
function fieldsFor(
  terrain: boolean,
  choices: { types: string[]; symbols: string[] },
  used: number,
  locked: boolean,
): FieldDef[] {
  const rows: FieldDef[] = [
    {
      kind: 'color',
      id: 'colour',
      path: 'colour',
      label: 'Colour',
      ...(used > 1 ? { help: `Used ${used} times in this setting.` } : {}),
    },
  ];
  if (used > 1 && !locked) {
    rows.push({ kind: 'checkbox', id: 'justOne', path: 'justOne', label: 'Just This One' });
  }
  if (!terrain) return rows;
  return [
    ...rows,
    { kind: 'text', id: 'name', path: 'name', label: 'Name' },
    {
      kind: 'select',
      id: 'baseType',
      path: 'baseType',
      label: 'Type',
      options: choices.types.map((value) => ({ value, label: title(value) })),
    },
    {
      kind: 'select',
      id: 'symbol',
      path: 'symbol',
      label: 'Symbol',
      help: 'Drawn by a Terrain Edge layer. By type gives water waves, and the others nothing.',
      options: [
        { value: AUTO, label: 'By type' },
        ...choices.symbols.map((value) => ({ value, label: title(value) })),
      ],
    },
    { kind: 'textarea', id: 'description', path: 'description', label: 'Description' },
    {
      kind: 'select',
      id: 'inkOnDark',
      path: 'inkOnDark',
      label: 'Ink Over It',
      options: [
        { value: 'false', label: 'Ink' },
        { value: 'true', label: 'Ink on dark' },
      ],
    },
  ];
}

/** The fields picked from a list, each pick an undo step of its own. */
const PICKED: ReadonlySet<string> = new Set(['baseType', 'symbol', 'inkOnDark']);

interface Ctx {
  version: number;
  justOne: boolean;
}

/** A colour drag: the slots it started with, and its undo step. */
interface Drag {
  slots: string[];
  token: Promise<number>;
}

interface Props {
  mapId: string;
  theme: { id: string; path: string };
  slot: string;
  onClose: () => void;
}

export function SettingEditor({ mapId, theme, slot, onClose }: Props) {
  const mirror = useMirror();
  const channel = useChannel();
  const version = useDocumentVersion();
  const [justOne, setJustOne] = useState(false);
  const drag = useRef<Drag | null>(null);
  const facts = settingFacts(mirror, theme.id);
  if (!facts) return null;
  const terrainId = slot.startsWith('terrain:') ? slot.slice('terrain:'.length) : null;
  const terrain = () =>
    (mirror.node(theme.id)?.values?.terrains as Terrain[] | undefined)?.find(
      (t) => t.id === terrainId,
    );
  const role = () => mapRoles(mirror, mapId).find((r) => `role:${r.key}` === slot);
  const linked = facts.uses[slot] ?? [slot];
  const heading =
    (terrainId ? terrain()?.name || title(terrain()?.baseType ?? '') : role()?.label) ?? '';

  const run = (id: string, payload: object, coalesce?: string) =>
    channel.run(id, payload, coalesce).then(
      () => undefined,
      (e) => ({ error: messageOf(e) }),
    );
  const scope: Scope<string, Record<string, unknown>> = {
    schema: {
      version: 1,
      groups: [
        {
          id: 'slot',
          rows: fieldsFor(
            terrainId !== null,
            {
              types: terrainChoices(mirror, 'baseType'),
              symbols: terrainChoices(mirror, 'symbol'),
            },
            // mid-drag the count holds, though the colour may pass through another
            drag.current?.slots.length ?? linked.length,
            facts.locked,
          ),
        },
      ],
    },
    read: (_, ctx: Ctx) => {
      const t = terrain();
      return {
        colour: terrainId ? cssColour(t?.colour) : role()?.fill,
        justOne: ctx.justOne,
        name: t?.name ?? '',
        baseType: t?.baseType,
        symbol: t?.symbol ?? AUTO,
        description: t?.description ?? '',
        inkOnDark: String(t?.inkOnDark === true),
      };
    },
    write: (key, value) => {
      if (key === 'justOne') return setJustOne(Boolean(value));
      if (key === 'colour') {
        const colour = parseColour(value);
        if (!colour) return;
        const slots = drag.current?.slots ?? (justOne ? [slot] : linked);
        return run('setting.set-colour', { at: theme.path, slots, colour });
      }
      // typing coalesces into one undo step per field
      return run(
        'setting.set-terrain',
        { at: theme.path, id: terrainId, key, value },
        PICKED.has(key) ? undefined : `${theme.id}:${slot}:${key}`,
      );
    },
    gesture: {
      begin: () => {
        drag.current = { slots: justOne ? [slot] : linked, token: channel.begin('Set Colour') };
      },
      end: () => {
        const token = drag.current?.token;
        drag.current = null;
        token?.then((t) => channel.end(t)).catch((e) => console.error('[setting] end', e));
      },
    },
  };
  // registered on each render: the fields follow the count and the lock
  registerScope(SCOPE, scope);

  return (
    <section aria-label={`Edit ${heading}`} className="-mx-3 mt-2 border-sidebar-border border-t">
      <header className="flex items-center gap-2 px-3 pt-2">
        <h3 className="truncate font-medium text-xs">{heading}</h3>
        {facts.locked && <MakeItOurs mapId={mapId} className="ml-auto" />}
        <Button
          size="icon-xs"
          variant="ghost"
          aria-label="Close"
          className={facts.locked ? undefined : 'ml-auto'}
          onClick={onClose}
        >
          <Icons.X />
        </Button>
      </header>
      {facts.maps.length > 1 && (
        <p className="px-3 pt-1 text-muted-foreground text-xs">Used by {facts.maps.join(', ')}.</p>
      )}
      <PropertyPanel
        scopeKey={SCOPE}
        selection={slot}
        ctx={{ version, justOne } satisfies Ctx}
        readOnly={facts.locked}
        // each field under its own label, so Just This One is a box beside its words
        labelLayout="auto"
      />
    </section>
  );
}
