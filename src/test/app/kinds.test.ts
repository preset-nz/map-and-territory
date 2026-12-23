// Every kind and key `kinds.ts` names exists in the model's schema (`schema.json`, written by
// the model crate's `tests/schema.rs`).
import {
  ADD_LAYERS,
  ANCHORS,
  FILE_REFS,
  HATCH_ADD,
  HATCH_DISCONNECT,
  isFurniture,
  kindTitle,
  LAYER_REFS,
  NAMED_IN_MENU,
  NOT_DUPLICABLE,
  PLACEHOLDERS,
  SETTING_REFS,
  STRIP_VALUES,
  UNTITLED_ROWS,
  VALUE_COMMANDS,
} from '@/app/kinds';
import schema from '../schema.json';

const types = new Map(
  schema.types.map((t) => [
    t.name,
    {
      values: (t.values ?? []).map((v) => v.key),
      refs: ('refs' in t ? t.refs : []) as string[],
    },
  ]),
);

/** `type.key` entries the schema has no such value or reference for. */
const unknown = (keys: Iterable<string>, of: 'values' | 'refs') =>
  [...keys].filter((k) => {
    const [type, key] = k.split('.') as [string, string];
    return !types.get(type)?.[of].includes(key);
  });

describe('kind facts', () => {
  it('names only kinds the model declares', () => {
    const named = [
      ...ANCHORS,
      ...NOT_DUPLICABLE,
      ...NAMED_IN_MENU,
      ...UNTITLED_ROWS,
      ...[...ADD_LAYERS, HATCH_ADD, HATCH_DISCONNECT].map((a) => a.kind),
      ...Object.values(LAYER_REFS).flatMap((r) => r.of),
    ];
    expect(named.filter((t) => !types.has(t))).toEqual([]);
  });

  it('keys its tables by values and references those kinds have', () => {
    expect(unknown(Object.keys(VALUE_COMMANDS), 'values')).toEqual([]);
    expect(unknown(Object.keys(PLACEHOLDERS), 'values')).toEqual([]);
    expect(unknown(STRIP_VALUES, 'values')).toEqual([]);
    for (const refs of [FILE_REFS, SETTING_REFS, LAYER_REFS]) {
      expect(unknown(Object.keys(refs), 'refs')).toEqual([]);
    }
  });

  it('places a reference field after a value the kind has', () => {
    const after = Object.entries({ ...FILE_REFS, ...SETTING_REFS }).flatMap(([k, r]) =>
      r.after ? [`${k.split('.')[0]}.${r.after}`] : [],
    );
    expect(unknown(after, 'values')).toEqual([]);
  });

  it('reads titles and furniture from the schema', () => {
    expect(kindTitle(schema, 'hexgrid')).toBe('Hex Grid');
    expect(kindTitle(schema, 'nothing')).toBe('nothing');
    expect(ADD_LAYERS.filter((a) => isFurniture(schema, a.kind)).map((a) => a.kind)).toEqual([
      'title',
      'compass',
    ]);
  });
});
