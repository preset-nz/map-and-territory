import { useMirror, useNode } from '@preset.nz/pom';
import { StatusItem, StatusSpacer } from '@preset.nz/ux-kit';
import { kindTitle } from './kinds';
import { notice } from './notice';
import { hexName, mapPaletteName } from './scene/frame';
import { displayName } from './scene/tree';
import { selection, useActiveMapId } from './selection';
import { pointerHex, tools } from './tools/tools';

const TOOL_NAMES = {
  paint: 'Paint',
  erase: 'Erase',
  fill: 'Fill',
  select: 'Select',
  outline: 'Outline',
  location: 'Add Location',
  'location-move': 'Move Location',
  'location-delete': 'Delete Location',
} as const;

/** Active tool and the hex under the pointer on the left; palette and selection on the right. */
export function StatusContent() {
  const tool = tools.use();
  const hex = pointerHex.use();
  const mirror = useMirror();
  const mapId = useActiveMapId();
  const selected = selection.use();
  const selectedRow = useNode('id' in selected ? selected.id : null);
  const message = notice.use();
  const palette = mapId ? (mapPaletteName(mirror, mapId) ?? 'Default') : null;
  const name = mapId && hex ? hexName(mirror, mapId, hex) : null;
  const what =
    selected.kind === 'campaign'
      ? kindTitle(mirror.schema, 'campaign')
      : selectedRow
        ? displayName(selectedRow, mirror.schema)
        : null;
  return (
    <>
      <StatusItem label="Tool">{TOOL_NAMES[tool]}</StatusItem>
      <StatusItem label="Hex" title={hex ? `${hex.q}, ${hex.r}` : undefined}>
        {name ?? '—'}
      </StatusItem>
      {message && <StatusItem label={message.label}>{message.text}</StatusItem>}
      <StatusSpacer />
      {palette && <StatusItem label="Setting">{palette}</StatusItem>}
      {what && <StatusItem label="Selected">{what}</StatusItem>}
    </>
  );
}
