// The inspector's schema: a kind's values (the registry schema the view carries) as a facets
// `PropertySchema`, and a field edit as a `value.set`. Generic over kinds, so a new layer kind
// gets its panel from its declaration; the bridge in `@preset.nz/pom` (design pom.md, "The
// facets bridge") replaces this when it is built. Values with a shape (paths, voxels, terrain
// lists) have no field and are left to their tools.
import type { DisabledWhenAny, FieldDef, FileFilter, PropertySchema } from '@preset.nz/facets';
import { cssColour } from '../scene/colour';

export interface ValueInfo {
  key: string;
  kind: string;
  range?: [number, number];
  choices?: string[];
  soft_max?: boolean;
  /** The kind's words (rhizome's `ValueSchema`): what a person calls the value, and what it does. */
  label?: string;
  description?: string;
  choice_labels?: Record<string, string>;
}

/**
 * A label for a key the kind gave no words: a reference (rhizome 0.1.7 has no words for one,
 * triage 5), or a value in a test. The kind's own `label` wins wherever there is one.
 */
export const label = (key: string): string =>
  key.replace(/([a-z])([A-Z])/g, '$1 $2').replace(/^./, (c) => c.toUpperCase());

/** What the panel and the undo title call a value: the kind's label, else the key in words. */
export const labelOf = (v: ValueInfo | undefined, key: string): string => v?.label ?? label(key);

const title = (choice: string): string =>
  choice.replace(/(^|[-: ])(\w)/g, (_, a, c) => a + c.toUpperCase());

/**
 * A reference to a file, drawn as facets' `file` field (a path as written). The registry's
 * schema lists a type's references by key only, so what a field needs lives here, keyed
 * `type.key`. `command` is what a change runs; `null` clears the reference. A reference not
 * listed has no field.
 */
interface FileRef {
  command: string;
  recentKey: string;
  filters: FileFilter[];
  title: string;
  /** The value the field sits after; at the end when absent or not on the kind. */
  after?: string;
  /** The field's label, as a reference has no words of its own (triage 5); else the key in words. */
  label?: string;
}

const FILE_REFS: Record<string, FileRef> = {
  'freeform.texture': {
    command: 'freeform.set-texture',
    recentKey: 'texture',
    filters: [{ name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'webp'] }],
    title: 'Choose a Texture',
    after: 'renderMode',
  },
  'image.file': {
    command: 'image.set-file',
    recentKey: 'image',
    filters: [{ name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'webp'] }],
    title: 'Choose an Image',
    after: 'blend',
    label: 'Image',
  },
  'paper.texture': {
    command: 'paper.set-texture',
    recentKey: 'texture',
    filters: [{ name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'webp'] }],
    title: 'Choose a Paper Texture',
    after: 'color',
  },
};

/**
 * A reference to a setting (a theme node), drawn as a `select` named by the setting. The names
 * come from the model's `palette.catalogue`, passed to `schemaFor`; only the words live here.
 * Keyed `type.key`.
 */
const SETTING_REFS: Record<string, { help: string; after: string; follows: boolean }> = {
  'campaign.palette': {
    help: 'The setting every map follows unless it picks its own.',
    after: 'description',
    follows: false,
  },
  'map.palette': {
    help: 'The setting this map draws with: its terrains and colours.',
    after: 'description',
    follows: true,
  },
};

/**
 * A reference to another layer on the same map (epic 35 story 10), drawn as a `select` of the
 * map's layers of one type by name. `command` is what a pick runs, with `{ at, source: <path> }`.
 * Keyed `type.key`; it leads the panel.
 */
const LAYER_REFS: Record<string, { command: string; label: string; help: string; of: string[] }> = {
  'hatch.source': {
    command: 'hatch.link',
    label: 'Source',
    help: 'The Freeform or Hex Noise layer this one hatches. Picking another re-links it, and drops the hexes a disconnected layer holds of its own. A Hex Noise layer hatches only in paint mode.',
    of: ['freeform', 'hex-noise'],
  },
};

/** Whether a layer can be picked in a layer reference: a Hex Noise layer only in paint mode. */
const pickable = (row: { type?: string; values?: Record<string, unknown> }): boolean =>
  row.type !== 'hex-noise' || row.values?.mode === 'paint';

/** The select's value for a layer that has no source: shown only while that is so. */
export const NONE = '__none__';

/** The command a change to a layer reference runs, when the type has one at that key. */
export function layerRefCommand(type: string, key: string): string | undefined {
  return LAYER_REFS[`${type}.${key}`]?.command;
}

/** The mirror, as far as a layer reference needs it: a node's parent, order and name. */
export interface LayerRows {
  node(id: string):
    | {
        type?: string;
        parent?: string | null;
        values?: Record<string, unknown>;
        orders?: Record<string, readonly string[]>;
        refs?: Record<string, { node?: string }>;
      }
    | undefined;
}

/**
 * The options of a layer reference on node `id`: the map's layers of the wanted type, by name, in
 * the layer list's order (top first). A node with no layer behind its reference also offers
 * "None", as the value it shows; a linked one never does (Disconnect is the way to unlink).
 */
export function layerOptions(
  rows: LayerRows,
  id: string | undefined,
  type: string,
  key: string,
): { value: string; label: string }[] {
  const ref = LAYER_REFS[`${type}.${key}`];
  const node = id ? rows.node(id) : undefined;
  if (!ref || !node) return [];
  const map = node.parent ? rows.node(node.parent) : undefined;
  const options = [...(map?.orders?.layers ?? [])].reverse().flatMap((layer) => {
    const row = rows.node(layer);
    if (!row?.type || !ref.of.includes(row.type)) return [];
    // the layer already linked stays listed even when it no longer can be picked (a noise layer
    // since switched to shape mode): it is what the select shows
    if (!pickable(row) && layer !== node.refs?.[key]?.node) return [];
    const name = row.values?.name;
    return [
      { value: layer, label: typeof name === 'string' && name.trim() ? name : title(row.type) },
    ];
  });
  return linkedLayer(rows, node.refs?.[key]?.node)
    ? options
    : [{ value: NONE, label: 'None' }, ...options];
}

const linkedLayer = (rows: LayerRows, id: string | undefined): string | undefined =>
  id && rows.node(id) ? id : undefined;

/** The select's value for a layer reference: the linked layer's id, or None. */
export const layerRefValue = (rows: LayerRows, id: string | undefined): string =>
  linkedLayer(rows, id) ?? NONE;

/** The select's value for a map that follows the campaign's setting. */
export const FOLLOW = '__follow__';

/** Whether a type's reference is a setting field, and whether it can follow the campaign. */
export function settingRef(type: string, key: string): { follows: boolean } | undefined {
  return SETTING_REFS[`${type}.${key}`];
}

/** The mirror, as far as a setting's name needs it: the theme node's `name`. */
export interface ThemeNames {
  node(id: string): { values?: Record<string, unknown> } | undefined;
}

/** The select's options for a setting field; a map's lead with the follow entry. */
export function settingOptions(
  names: readonly string[],
  follows: boolean,
  campaignSetting: string | null,
): { value: string; label: string }[] {
  const own = names.map((n) => ({ value: n, label: n }));
  if (!follows) return own;
  const label = campaignSetting ? `Campaign's (${campaignSetting})` : "Campaign's";
  return [{ value: FOLLOW, label }, ...own];
}

/** Whether a type's reference is a file field, and the command a change to it runs. */
export function fileRefCommand(type: string, key: string): string | undefined {
  return FILE_REFS[`${type}.${key}`]?.command;
}

/**
 * What an empty override field says will print (map furniture §4), keyed `type.key`. facets'
 * placeholder is a fixed string on the schema, which is built once per kind, so it names the
 * source rather than showing the map's name itself.
 */
const PLACEHOLDERS: Record<string, string> = {
  'title.title': "The map's name",
  'compass.labelN': 'N',
  'compass.labelE': 'E',
  'compass.labelS': 'S',
  'compass.labelW': 'W',
};

/**
 * Values whose change runs a command of the model's rather than `value.set`, keyed `type.key`.
 * The command takes `{ at, <key>: value }`: a compass's style resets its labels in the same
 * step (epic 24).
 */
const VALUE_COMMANDS: Record<string, string> = {
  'compass.style': 'compass.set-style',
  // making a booklet makes its pages in the same step (epic 32); Double-sided changes the
  // step, so it pads the pages too (the campaign's check refuses a plain value.set that breaks it)
  'campaign.booklet': 'booklet.set',
  'campaign.doubleSided': 'booklet.set',
};

/** The command a change to a value runs, when it isn't a plain `value.set`. */
export function valueCommand(type: string, key: string): string | undefined {
  return VALUE_COMMANDS[`${type}.${key}`];
}

/**
 * Values with no field in the panel because the setting strip sets them, keyed `type.key`: a
 * hex noise layer's terrain is picked from the setting's swatches, not typed.
 */
const STRIP_VALUES = new Set(['hex-noise.terrain']);

/** A compass's words for E, S and W: only a cardinal set on a style that points four ways. */
const COMPASS_SIDE_WORDS = new Set(['labelE', 'labelS', 'labelW']);

/** An image layer's values that place its image. */
const IMAGE_PLACING = new Set(['fit', 'scale', 'offsetX', 'offsetY', 'rotation']);

/**
 * Values a freeform layer only uses in texture-fill mode are disabled otherwise. This is the
 * panel's, not the kind's: rhizome 0.1.7 has no condition on a value to declare it in Rust.
 * Move it onto the kind when rhizome has one.
 */
function disabledWhen(
  type: string,
  key: string,
  values: readonly ValueInfo[],
): DisabledWhenAny | undefined {
  if (type === 'image' && IMAGE_PLACING.has(key)) {
    // nothing to fit, scale, move or turn until an image is set
    return { path: 'file', equals: null };
  }
  if (type === 'compass' && COMPASS_SIDE_WORDS.has(key)) {
    // a set without the direction, or a style that points one way, never prints it
    return [
      { path: 'labels', notEquals: 'cardinal' },
      { path: 'style', equals: 'mark' },
      { path: 'style', equals: 'arrow' },
    ];
  }
  if (type === 'compass' && key === 'labelN') {
    return { path: 'labels', equals: 'none' };
  }
  if (type === 'hexgrid' && key === 'color') {
    // the palette's line colour wins while it is on
    return { path: 'usePaletteColor', equals: true };
  }
  if (type === 'hexgrid' && key === 'lineWidth') {
    // a hairline is always one device pixel, whatever the width says
    return { path: 'hairline', equals: true };
  }
  if (type === 'hexgrid' && (key === 'dashLength' || key === 'gapLength')) {
    // a solid line has no marks to space
    return { path: 'lineStyle', equals: 'solid' };
  }
  if (
    type === 'hexgrid' &&
    (key === 'widthNoise' || key === 'noiseScale' || key === 'joinCorners')
  ) {
    // width noise is drawn on solid lines only, and a hairline has no width to vary
    return [
      { path: 'lineStyle', notEquals: 'solid' },
      { path: 'hairline', equals: true },
    ];
  }
  if (type === 'paper' && /^texture[A-Z]/.test(key) && values.some((v) => v.key === key)) {
    // nothing to blend, fit or scale until an image is set
    return { path: 'texture', equals: null };
  }
  const modes = values.find((v) => v.key === 'renderMode');
  if (type !== 'freeform' || !modes?.choices?.includes('texture-fill')) return undefined;
  if (key === 'texture' || /^texture[A-Z]/.test(key)) {
    return { path: 'renderMode', notEquals: 'texture-fill' };
  }
  return undefined;
}

/** The facets field for one value, or null when it has none. */
export function fieldFor(v: ValueInfo): FieldDef | null {
  const base = {
    id: v.key,
    path: v.key,
    label: labelOf(v, v.key),
    ...(v.description ? { help: v.description } : {}),
  };
  switch (v.kind) {
    case 'bool':
      return { ...base, kind: 'checkbox' };
    case 'text':
      return { ...base, kind: 'text' };
    case 'colour':
      return { ...base, kind: 'color' };
    case 'choice':
      return {
        ...base,
        kind: 'select',
        options: (v.choices ?? []).map((value) => ({
          value,
          label: v.choice_labels?.[value] ?? title(value),
        })),
      };
    case 'int':
    case 'float': {
      const integer = v.kind === 'int';
      const [min, max] = v.range ?? [undefined, undefined];
      const step = integer
        ? 1
        : max !== undefined && min !== undefined && max - min <= 1
          ? 0.01
          : 0.1;
      // a soft max is a control's end, not a limit: a number box lets it go past
      const bounded = min !== undefined && max !== undefined && !v.soft_max;
      return bounded && !integer
        ? { ...base, kind: 'slider', min, max, step }
        : { ...base, kind: 'number', min, max: v.soft_max ? undefined : max, step, integer };
    }
    default:
      return null;
  }
}

/** A kind's values as one group of fields, in declaration order. */
export function schemaFor(
  values: readonly ValueInfo[],
  refs: readonly string[] = [],
  type = '',
  settings: readonly string[] = [],
  campaignSetting: (ctx: unknown) => string | null = () => null,
  layerChoices: (ctx: unknown, key: string) => { value: string; label: string }[] = () => [],
): PropertySchema {
  const rows: FieldDef[] = [];
  const layerFields = refs.flatMap((key): FieldDef[] => {
    const ref = LAYER_REFS[`${type}.${key}`];
    if (!ref) return [];
    return [
      {
        kind: 'select',
        id: key,
        path: key,
        label: ref.label,
        help: ref.help,
        optionsProvider: (ctx) => layerChoices(ctx, key),
      },
    ];
  });
  rows.push(...layerFields);
  const settingFields = settings.length
    ? refs.flatMap((key) => {
        const ref = SETTING_REFS[`${type}.${key}`];
        if (!ref) return [];
        const field: FieldDef = {
          kind: 'select',
          id: key,
          path: key,
          label: 'Setting',
          help: ref.help,
          optionsProvider: (ctx) => settingOptions(settings, ref.follows, campaignSetting(ctx)),
        };
        return [{ field, after: ref.after }];
      })
    : [];
  const fileFields = refs.flatMap((key) => {
    const ref = FILE_REFS[`${type}.${key}`];
    if (!ref) return [];
    const field: FieldDef = {
      kind: 'file',
      id: key,
      path: key,
      label: ref.label ?? label(key),
      recentKey: ref.recentKey,
      filters: ref.filters,
      title: ref.title,
    };
    return [{ field, after: ref.after }];
  });
  const place = (after: string) => {
    for (const f of settingFields.filter((f) => f.after === after)) rows.push(f.field);
    for (const f of fileFields.filter((f) => f.after === after)) rows.push(f.field);
  };
  for (const v of values) {
    if (STRIP_VALUES.has(`${type}.${v.key}`)) continue;
    const f = fieldFor(v);
    if (f) rows.push(f);
    place(v.key);
  }
  for (const f of [...settingFields, ...fileFields]) {
    if (!rows.includes(f.field)) rows.push(f.field);
  }
  for (const f of rows) {
    const when = disabledWhen(type, 'path' in f && f.path ? f.path : '', values);
    if (when) f.disabledWhen = when;
    const placeholder = PLACEHOLDERS[`${type}.${f.id}`];
    if (placeholder && f.kind === 'text') f.placeholder = placeholder;
  }
  return { version: 1, groups: [{ id: 'values', rows }] };
}

/** A CSS colour (`#rrggbb` or `#rrggbbaa`) as a rhizome colour, or undefined if it isn't one. */
export function parseColour(css: unknown): [number, number, number, number] | undefined {
  if (typeof css !== 'string') return undefined;
  const m = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(css);
  if (!m) return undefined;
  const n = Number.parseInt(m[1]!, 16);
  const a = m[2] ? Number.parseInt(m[2], 16) / 255 : 1;
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255, a];
}

/** The panel's flat values for a row: colours as CSS, the rest as stored. */
export function readValues(
  values: Record<string, unknown> | undefined,
  info: readonly ValueInfo[],
): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const v of info) {
    const stored = values?.[v.key];
    out[v.key] = v.kind === 'colour' ? cssColour(stored) : stored;
  }
  return out;
}

/** A node's references as the panel's values: a file's path as written, a setting's name; null when unset (a map's setting then reads as following the campaign). */
export function readRefs(
  refs: Record<string, { file?: string; node?: string }> | undefined,
  keys: readonly string[],
  type: string,
  rows?: ThemeNames & LayerRows,
): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const key of keys) {
    if (FILE_REFS[`${type}.${key}`]) out[key] = refs?.[key]?.file ?? null;
    if (LAYER_REFS[`${type}.${key}`] && rows) out[key] = layerRefValue(rows, refs?.[key]?.node);
    const setting = SETTING_REFS[`${type}.${key}`];
    if (setting) {
      const id = refs?.[key]?.node;
      const name = id ? rows?.node(id)?.values?.name : undefined;
      out[key] = typeof name === 'string' ? name : setting.follows ? FOLLOW : null;
    }
  }
  return out;
}

/** The words of a refused command, from whatever the transport rejected with. */
export function messageOf(error: unknown): string {
  if (typeof error === 'string') return error;
  if (error instanceof Error) return error.message;
  if (error && typeof error === 'object' && 'message' in error) return String(error.message);
  return String(error);
}

/** What `value.set` is sent for a panel edit: colours back to rhizome's form. */
export function writeValue(info: ValueInfo | undefined, value: unknown): unknown {
  return info?.kind === 'colour' ? (parseColour(value) ?? value) : value;
}
