// The right panel: a facets panel over the selected node's kind (epic 03). Edits are
// `value.set` through the channel, apart from file fields and the few values a model command
// owns (`valueCommand`); a slider or number drag is one gesture, so one undo step.

import { useDocument } from '@preset.nz/app-kit';
import {
  PropertyPanel,
  registerBuiltinRenderers,
  registerScope,
  type Scope,
} from '@preset.nz/facets';
import { type Channel, type Mirror, useMirror, useNode } from '@preset.nz/pom';
import { Button } from '@preset.nz/ux-kit';
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { EDGE_KINDS } from '@/layers/adapters/coast';
import { useChannel } from '../document';
import { setDocumentFolder } from '../files';
import { type OwnSetting, useOwnSettings } from '../mirror';
import { CAMPAIGN_PATH, mapTerrains, placedLayout, settingFollowers } from '../scene/frame';
import { displayName, type TreeRow } from '../scene/tree';
import { isForeign, owningMapId, selection, useActiveMapId } from '../selection';
import {
  coastFields,
  coastWrite,
  FOLLOW,
  fileRefCommand,
  labelOf,
  layerOptions,
  layerRefCommand,
  messageOf,
  NONE,
  OWN,
  readCoast,
  readRefs,
  readValues,
  schemaFor,
  settingRef,
  type TerrainName,
  type ValueInfo,
  valueCommand,
  writeValue,
} from './schema';

registerBuiltinRenderers();

interface Ctx {
  mirror: Mirror;
  channel: Channel;
  /** The campaign file's folder: a change to it re-reads the file fields' Missing check. */
  folder?: string | null;
  /** The node the panel shows, for a field whose options depend on it (a layer reference). */
  target?: string | null;
  /** The settings of one's own, listed above the built-ins. */
  own?: readonly OwnSetting[];
}
interface Target {
  id: string;
}

const scopeKey = (type: string, layout = true) =>
  layout ? `inspector:${type}` : `inspector:${type}:no-layout`;

/** The map a node's layout is about: the map itself, or the one on a page. */
const layoutMap = (row: Pick<TreeRow, 'id' | 'type' | 'refs'> | undefined) =>
  row?.type === 'map' ? row.id : row?.type === 'page' ? (row.refs?.map?.node ?? null) : null;

/**
 * Whether a node's Layout field shows (epic 32 story 4b): a page's while it has a map, a
 * map's while it is on no page. `placed` is the layout of the page the map is on.
 */
export const showsLayout = (type: string, placed: string | undefined) =>
  type === 'page' ? placed !== undefined : type !== 'map' || placed === undefined;

const infoOf = (mirror: Mirror, type: string): ValueInfo[] =>
  (mirror.schema.types.find((t) => t.name === type)?.values ?? []) as ValueInfo[];

const refsOf = (mirror: Mirror, type: string): string[] =>
  mirror.schema.types.find((t) => t.name === type)?.refs ?? [];

/** The names of the built-in settings, from the model's catalogue; fetched once. */
let catalogue: Promise<string[]> | null = null;
function settingNames(channel: Channel): Promise<string[]> {
  catalogue ??= channel
    .run('palette.catalogue')
    .then((ran) => {
      // a text outcome comes back as `{ text }` (pom's `Ran`)
      if (typeof ran !== 'object' || !('text' in ran)) throw new Error('no catalogue text');
      return (JSON.parse(ran.text) as { name: string }[]).map((s) => s.name);
    })
    .catch((e) => {
      console.error('[inspector] palette.catalogue refused', e);
      catalogue = null;
      return [];
    });
  return catalogue;
}

/** The setting names, once the catalogue is in; empty until then. */
function useSettingNames(channel: Channel): string[] {
  const [names, setNames] = useState<string[]>([]);
  useEffect(() => {
    let live = true;
    settingNames(channel).then((n) => live && setNames(n));
    return () => {
      live = false;
    };
  }, [channel]);
  return names;
}

/** What the shown map follows when it sets no setting of its own: a base's, or the campaign's. */
function followed(ctx: unknown): { name: string | null; base?: string } {
  const c = ctx as Ctx | undefined;
  if (!c) return { name: null };
  const map = c.target ? c.mirror.node(c.target) : undefined;
  const above = settingFollowers(c.mirror, map).filter((r) => r !== map);
  const follower = above.find((r) => r.refs?.palette?.node);
  const id = follower?.refs?.palette?.node;
  const name = id ? c.mirror.node(id)?.values?.name : undefined;
  return {
    name: typeof name === 'string' ? name : null,
    base: follower?.type === 'map' ? displayName(follower as TreeRow, c.mirror.schema) : undefined,
  };
}

const tokens = new Map<string, Promise<number>>();

export function scopeOf(
  type: string,
  info: ValueInfo[],
  refs: string[],
  settings: string[] = [],
  terrains: TerrainName[] = [],
): Scope<Target, Record<string, unknown>> {
  const byKey = new Map(info.map((v) => [v.key, v]));
  const pathOf = (id: string, ctx: Ctx) => ctx.mirror.node(id)?.path;
  const schema = schemaFor(
    info,
    refs,
    type,
    settings,
    (ctx) => followed(ctx).name,
    (ctx, key) => {
      const c = ctx as Ctx | undefined;
      return c ? layerOptions(c.mirror, c.target ?? undefined, type, key) : [];
    },
    (ctx) => (ctx as Ctx | undefined)?.own ?? [],
    (ctx) => followed(ctx).base,
  );
  if (EDGE_KINDS.has(type)) schema.groups[0]!.rows.push(...coastFields(terrains, type));
  return {
    schema,
    read: (t, ctx: Ctx) => {
      const node = ctx.mirror.node(t.id);
      // a page from before it had a layout of its own shows the one it prints with
      const map = type === 'page' ? layoutMap(node) : null;
      const layout = map ? placedLayout(ctx.mirror, map) : undefined;
      return {
        ...readValues(node?.values, info),
        ...(layout ? { layout } : {}),
        ...readRefs(node?.refs, refs, type, ctx.mirror),
        ...(EDGE_KINDS.has(type) ? readCoast(node?.values, terrains) : {}),
      };
    },
    write: (key, value, t, ctx: Ctx) => {
      const at = pathOf(t.id, ctx);
      if (!at) return;
      if (settingRef(type, key)) {
        // A setting field: the model makes or reuses the theme; follow clears a map's reference.
        const picked = String(value ?? '');
        const args =
          value === FOLLOW || !value
            ? { at }
            : picked.startsWith(OWN)
              ? { at, theme: pathOf(picked.slice(OWN.length), ctx) }
              : { at, preset: value };
        ctx.channel
          .run('palette.use', args)
          .catch((e) => console.error('[inspector] palette.use refused', e));
        return;
      }
      const layerCommand = layerRefCommand(type, key);
      if (layerCommand) {
        // A layer field: the command checks the layer (a freeform one on the same map), and its
        // refusal comes back as the field's message. None is only ever the shown value.
        const source = value === NONE ? undefined : pathOf(String(value), ctx);
        if (!source) return;
        return ctx.channel.run(layerCommand, { at, source }).then(
          () => undefined,
          (e) => ({ error: messageOf(e) }),
        );
      }
      const command = fileRefCommand(type, key);
      if (command) {
        // A file field: the command checks the file, and its refusal (not an image, too
        // large, unreadable) comes back to the field as its message. An empty value clears.
        return ctx.channel.run(command, { at, file: value || null }).then(
          () => undefined,
          (e) => ({ error: messageOf(e) }),
        );
      }
      const listed = EDGE_KINDS.has(type)
        ? coastWrite(key, value, ctx.mirror.node(t.id)?.values)
        : null;
      if (listed) {
        ctx.channel
          .run('value.set', { at, ...listed })
          .catch((e) => console.error('[inspector] value.set refused', e));
        return;
      }
      const written = writeValue(byKey.get(key), value);
      const own = valueCommand(type, key);
      ctx.channel
        .run(own ?? 'value.set', own ? { at, [key]: written } : { at, key, value: written })
        .catch((e) => console.error(`[inspector] ${own ?? 'value.set'} refused`, e));
    },
    gesture: {
      begin: (key, t, ctx: Ctx) => {
        tokens.set(`${t.id}:${key}`, ctx.channel.begin(`Set ${labelOf(byKey.get(key), key)}`));
      },
      end: (key, t, ctx: Ctx) => {
        const token = tokens.get(`${t.id}:${key}`);
        tokens.delete(`${t.id}:${key}`);
        if (token) ctx.channel.end(token).catch((e) => console.error('[inspector] end', e));
      },
    },
  };
}

/** The id of what the inspector shows: the selected layer, map or campaign. */
function useSelectedId(): string | null {
  const mirror = useMirror();
  const selected = selection.use();
  if (selected.kind === 'layer' || selected.kind === 'map' || selected.kind === 'page')
    return selected.id;
  if (selected.kind === 'campaign') return mirror.nodeAt(CAMPAIGN_PATH)?.id ?? null;
  return null;
}

export function Inspector() {
  const mirror = useMirror();
  const channel = useChannel();
  const id = useSelectedId();
  const row = useNode(id);
  const mapId = useActiveMapId();
  // File fields resolve a relative path against the campaign file's folder. Set during render so
  // it is current before the fields below read it; a new folder gives a new ctx, so they re-check.
  const documentPath = useDocument()?.path ?? null;
  setDocumentFolder(documentPath);
  const own = useOwnSettings();
  const onPage = layoutMap(row);
  const placed = useSyncExternalStore(
    (f) => mirror.subscribe(f),
    () => (onPage ? placedLayout(mirror, onPage) : undefined),
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new `placed` re-reads the fields
  const ctx = useMemo<Ctx>(
    () => ({ mirror, channel, folder: documentPath, target: id, own }),
    [mirror, channel, documentPath, id, own, placed],
  );

  const settings = useSettingNames(channel);

  const type = row?.type;
  // a coast's fields name the terrains of its map's setting
  const terrains =
    type && EDGE_KINDS.has(type)
      ? mapTerrains(mirror, row?.parent ?? null).map(({ id, name }) => ({ id, name }))
      : [];
  const terrainKey = JSON.stringify(terrains);
  const layout = !type || showsLayout(type, placed);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `terrainKey` stands for `terrains`
  const registered = useMemo(() => {
    if (!type) return null;
    const info = infoOf(mirror, type).filter((v) => layout || v.key !== 'layout');
    if (info.length === 0) return null;
    registerScope(
      scopeKey(type, layout),
      scopeOf(type, info, refsOf(mirror, type), settings, terrains),
    );
    return type;
  }, [mirror, type, mirror.schema, settings, terrainKey, layout]);

  if (id && row && isForeign(mirror, id, mapId)) {
    return <InBase id={id} mapId={owningMapId(mirror, id)} />;
  }
  if (!id || !row || !registered) {
    return <p className="p-3 text-sm text-muted-foreground">Nothing selected.</p>;
  }
  return (
    <PropertyPanel
      scopeKey={scopeKey(registered, layout)}
      selection={{ id }}
      ctx={ctx}
      emptyState={<p className="p-3 text-sm text-muted-foreground">Nothing to edit.</p>}
    />
  );
}

/** A base map's layer picked in a view: not edited from here, with the way to where it is. */
function InBase({ id, mapId }: { id: string; mapId: string | null }) {
  const mirror = useMirror();
  const map = mapId ? mirror.node(mapId) : undefined;
  const base = map ? displayName(map as TreeRow, mirror.schema) : 'the base map';
  return (
    <div className="flex flex-col items-start gap-2 p-3 text-sm text-muted-foreground">
      <p>This belongs to {base}. Edit it there.</p>
      <Button size="sm" variant="outline" onClick={() => selection.selectLayer(id)}>
        Open {base}
      </Button>
    </div>
  );
}
