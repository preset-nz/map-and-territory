// What the webview alone knows about each node kind (epic 33 story 7). What Rust declares and
// the mirrored schema carries (a kind's title, its group, its values' words, choices and
// defaults) is read from the schema, not written again here. `kinds.test.ts` checks every kind
// and key named here against the schema.
import type { FileFilter } from '@preset.nz/facets';

/** The part of the mirrored schema read about kinds: a pom `Schema` fits it. */
export interface KindSchema {
  types: readonly { name: string; label?: string; group?: string }[];
}

const typeOf = (schema: KindSchema, type: string) => schema.types.find((t) => t.name === type);

/** A kind's title, as Rust declares it; the type's id when the schema has none. */
export const kindTitle = (schema: KindSchema, type: string): string =>
  typeOf(schema, type)?.label ?? type;

/** Whether a kind is furniture: in the map's `furniture`, drawn after `layers` (map furniture §1). */
export const isFurniture = (schema: KindSchema, type: string): boolean =>
  typeOf(schema, type)?.group === 'furniture';

// The model declares these too (`not_deletable`, `pinned_first`, `not_duplicable`), but the
// schema doesn't carry them.
/** Every map's fixed first and last layer: nothing deletes, duplicates or moves them. */
export const ANCHORS: ReadonlySet<string> = new Set(['paper', 'hexgrid']);
/** Kinds that can be renamed and deleted but not duplicated. */
export const NOT_DUPLICABLE: ReadonlySet<string> = new Set(['location', 'page']);

/** Kinds Edit's Duplicate and Delete name in the menu; any other is a "Layer". */
export const NAMED_IN_MENU: ReadonlySet<string> = new Set([
  'campaign',
  'map',
  'page',
  'title',
  'compass',
]);

/** Kinds whose row, with a blank name, shows the type's id rather than its title. */
export const UNTITLED_ROWS: ReadonlySet<string> = new Set(['image', 'locations', 'location']);

/** A Layer menu item that adds a node of `kind`. Rust declares the item (`menu.rs`). */
export interface AddLayer {
  command: string;
  kind: string;
  /** The Phosphor icon the menu and toolbar show, by name. */
  icon?:
    | 'Waveform'
    | 'PaintBrushBroad'
    | 'Polygon'
    | 'Image'
    | 'MapPinArea'
    | 'Hash'
    | 'Waves'
    | 'Wall';
  toolbar?: boolean;
}

/** The adds that are a plain `node.add` on the active map, in toolbar order. */
export const ADD_LAYERS: readonly AddLayer[] = [
  { command: 'layer.add-hex-noise', kind: 'hex-noise', icon: 'Waveform', toolbar: true },
  { command: 'layer.add-freeform', kind: 'freeform', icon: 'PaintBrushBroad', toolbar: true },
  { command: 'layer.add-outline', kind: 'outline', icon: 'Polygon', toolbar: true },
  { command: 'layer.add-image', kind: 'image', icon: 'Image', toolbar: true },
  { command: 'layer.add-locations', kind: 'locations', icon: 'MapPinArea', toolbar: true },
  { command: 'layer.add-title', kind: 'title' },
  { command: 'layer.add-compass', kind: 'compass' },
];

/**
 * The hatch layer's menu items. Both run a command of the model's on the selected layer, and
 * Rust says whether it may run.
 */
export const HATCH_ADD = {
  command: 'layer.add-hatch',
  kind: 'hatch',
  runs: 'hatch.add',
  icon: 'Hash',
} as const;
/** The coast layer's menu item (epic 36): Rust's `coast.add` on the selected freeform layer. */
export const COAST_ADD = {
  command: 'layer.add-coast',
  kind: 'coast',
  runs: 'coast.add',
  icon: 'Waves',
} as const;
/** The terrain edge's menu item (epic 41): Rust's `terrain-edge.add`, as the coast's. */
export const TERRAIN_EDGE_ADD = {
  command: 'layer.add-terrain-edge',
  kind: 'terrain-edge',
  runs: 'terrain-edge.add',
  icon: 'Wall',
} as const;
export const HATCH_DISCONNECT = {
  command: 'layer.disconnect-hatch',
  kind: 'hatch',
  runs: 'hatch.disconnect',
  icon: 'LinkBreak',
} as const;

// The inspector's tables, keyed `type.key`.

/**
 * A reference to a file, drawn as facets' `file` field (a path as written). The registry's
 * schema lists a type's references by key only, so what a field needs lives here. `command` is
 * what a change runs; `null` clears the reference. A reference not listed has no field.
 */
export interface FileRef {
  command: string;
  recentKey: string;
  filters: FileFilter[];
  title: string;
  /** The value the field sits after; at the end when absent or not on the kind. */
  after?: string;
  /** The field's label, as a reference has no words of its own (triage 5); else the key in words. */
  label?: string;
}

export const FILE_REFS: Record<string, FileRef> = {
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
  'location.icon': {
    command: 'location.set-icon',
    recentKey: 'icon',
    filters: [{ name: 'Icons', extensions: ['svg', 'png'] }],
    title: 'Choose an Icon',
    after: 'category',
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
 */
export const SETTING_REFS: Record<string, { help: string; after: string; follows: boolean }> = {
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
 * It leads the panel.
 */
export const LAYER_REFS: Record<
  string,
  { command: string; label: string; help: string; of: string[] }
> = {
  'coast.source': {
    command: 'coast.link',
    label: 'Source',
    help: 'The Freeform layer whose painted land and sea this coast is drawn from. The layer’s own hex fill is replaced while the coast shows.',
    of: ['freeform'],
  },
  'terrain-edge.source': {
    command: 'coast.link',
    label: 'Source',
    help: 'The Freeform layer whose painted floor the wall goes round. The layer’s own hex fill is replaced while the terrain edge shows.',
    of: ['freeform'],
  },
  'hatch.source': {
    command: 'hatch.link',
    label: 'Source',
    help: 'The Freeform or Hex Noise layer this one hatches. Picking another re-links it, and drops the hexes a disconnected layer holds of its own. A Hex Noise layer in paint mode hatches its terrain; in shape mode it shades, darker hexes denser.',
    of: ['freeform', 'hex-noise'],
  },
};

/**
 * What an empty override field says will print (map furniture §4). facets' placeholder is a
 * fixed string on the schema, which is built once per kind, so it names the source rather than
 * showing the map's name itself. The compass's letters are `compass.rs`'s, which the schema
 * doesn't carry.
 */
export const PLACEHOLDERS: Record<string, string> = {
  'title.title': "The map's name",
  'compass.labelN': 'N',
  'compass.labelE': 'E',
  'compass.labelS': 'S',
  'compass.labelW': 'W',
};

/**
 * Values whose change runs a command of the model's rather than `value.set`. The command takes
 * `{ at, <key>: value }`: a compass's style resets its labels in the same step (epic 24).
 */
export const VALUE_COMMANDS: Record<string, string> = {
  'compass.style': 'compass.set-style',
  // making a booklet makes its pages in the same step (epic 32); Double-sided changes the
  // step, so it pads the pages too (the campaign's check refuses a plain value.set that breaks it)
  'campaign.booklet': 'booklet.set',
  'campaign.doubleSided': 'booklet.set',
};

/**
 * Values with no field in the panel because the setting strip sets them: a hex noise layer's
 * terrain is picked from the setting's swatches, not typed.
 */
export const STRIP_VALUES: ReadonlySet<string> = new Set(['hex-noise.terrain']);
