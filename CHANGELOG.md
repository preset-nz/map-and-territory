## 0.1.2 (2026-12-07)

### Features

- a hatch layer that reads a freeform layer
- draw the hatch layer with the shared hatch kernel
- each hatch mark a slightly different shade
- hatch marks stay sharp when a zoom settles
- paint and erase hexes in and out of a hatch layer
- disconnect a hatch layer from its source
- hatch variation reads at its default
- hatch in the grid's ink, one colour for every mark
- a hatch layer shows and changes its source
- a hatch layer can follow a hex noise layer
- a hatch shades a shape-mode hex noise layer
- a Hatching section shows what each hatch layer hatches
- open on the launch splash

### Fixes

- hatch ink turns lighter on near-black terrain
- facets 0.3.2, field labels keep their line height
- build demo-kit from packages' main worktree
- app-kit 0.1.7, the splash shows after a full-screen quit

## 0.1.1 (2026-11-12)

### Features

- record the demo video with just demo
- rebuild the guide's Sallow Fen, in Gloomy Garden
- notes under the places and a turned compass
- a texture on the paper, and a two-minute pace
- end on the map page and then its key
- end in Preview on the map, then its key, with descriptions

### Fixes

- name the map canvas
- any page of a booklet can show a map
- pick each terrain's swatch once

## 0.1.0 (2026-11-04)

The first public build. A hexmap editor for tabletop RPGs: paint terrain from a setting, ink a hex grid, add a title, a compass and locations, and export a PNG or a printable PDF zine page.

### Features

- A campaign holds maps; each map is a stack of layers: paper, freeform terrain, hex noise, outline, image, locations, title, compass and the hex grid.
- Nine built-in settings colour the terrain; a map can follow the campaign's or pick its own.
- Paint, Erase and Fill tools, with Undo and Redo for every edit.
- Export the active map as PNG, or the campaign's pages as a PDF.
- A native menu bar; the window comes back where it was.
