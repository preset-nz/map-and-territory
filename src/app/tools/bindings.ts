// Tool commands and the toolbar's document commands. Rust declares the ids and chords; the
// webview binds them. A bare-key chord (the tools' `1` to `6`) would be taken by the menu while
// a text field has focus, so tools are disabled then: a disabled item's key reaches the field.
import { type Binding, useTextFocus } from '@preset.nz/app-kit/core';
import { Icons } from '@preset.nz/ux-kit';
import { createElement, useMemo } from 'react';
import { useRun } from '../document';
import { ADD_LAYERS, COAST_ADD, HATCH_ADD, HATCH_DISCONNECT, TERRAIN_EDGE_ADD } from '../kinds';
import { MAPS_PATH } from '../scene/frame';
import { useViewMode } from '../view/mode';
import { LOCATION_TOOLS, TOOL_COMMANDS, type ToolId, tools } from './tools';

const ICONS: Record<ToolId, keyof typeof Icons> = {
  paint: 'PaintBrush',
  erase: 'Eraser',
  fill: 'PaintBucket',
  select: 'Cursor',
  outline: 'Polygon',
  location: 'MapPinPlus',
  'location-move': 'ArrowsOutCardinal',
  'location-delete': 'Trash',
};

const icon = (name: keyof typeof Icons) =>
  createElement(Icons[name] as unknown as React.ComponentType, null);

export function useToolBindings(): Record<string, Binding> {
  const active = tools.use();
  const typing = useTextFocus();
  const run = useRun();
  // nothing is painted in Booklet mode
  const painting = useViewMode() === 'map';
  return useMemo(() => {
    const out: Record<string, Binding> = {};
    for (const [id, tool] of Object.entries(TOOL_COMMANDS)) {
      out[id] = {
        icon: icon(ICONS[tool]),
        pressed: active === tool,
        enabled: painting && !typing,
        run: () => tools.set(tool),
      };
    }
    // Map > New Map runs natively in Rust; this binding is the toolbar's way to the same step.
    out['map-new'] = {
      icon: icon('MapTrifold'),
      run: () => run('node.add', { parent: MAPS_PATH, type: 'map' }),
    };
    return out;
  }, [active, typing, run, painting]);
}

/** Icons for the Layer menu's adds, merged over their scene bindings. */
export const LAYER_ICONS: Record<string, React.ReactNode> = Object.fromEntries(
  [...ADD_LAYERS, HATCH_ADD, COAST_ADD, TERRAIN_EDGE_ADD, HATCH_DISCONNECT].flatMap((a) =>
    a.icon ? [[a.command, icon(a.icon)]] : [],
  ),
);

/** The panel toggles at the toolbar's ends (ux-patterns, Side panels); the right one is mirrored. */
export const PANEL_ICONS = {
  left: icon('SidebarSimple'),
  right: createElement(
    Icons.SidebarSimple as unknown as React.ComponentType<{ className?: string }>,
    {
      className: '-scale-x-100',
    },
  ),
};

/** The toolbar: the left panel toggle, New Map, the layer adds, the tools, and the right panel toggle at the far end. */
export const TOOLBAR = {
  leading: ['view.toggle-left-panel'],
  groups: [
    ['map-new'],
    ADD_LAYERS.filter((a) => a.toolbar).map((a) => a.command),
    [
      ...Object.keys(TOOL_COMMANDS).filter((id) => !LOCATION_TOOLS.includes(id)),
      { id: 'tool.locations', label: 'Location Tools', items: LOCATION_TOOLS },
    ],
  ],
  trailing: ['view.toggle-right-panel'],
};
