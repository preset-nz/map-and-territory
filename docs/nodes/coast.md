---
title: Coast
node: coast
group: layer
category: painting
summary: A smooth coast line over a freeform layer, with land and sea filled right up to it.
thumbnail: img/coast-thumb.webp
---

# Coast

<!-- generated:begin — preset-docs rewrites this block; write outside it -->
A smooth coast line over a freeform layer, with land and sea filled right up to it.

| Control | Range | Default | What it does |
|---|---|---|---|
| Name | text | Coast | What the layer is called in the layer list. |
| Visible | on or off | on | Whether the layer is drawn. |
| Opacity | 0 to 1 | 1 | How much of the layer shows through; 0 hides it, 1 draws it in full. |
| Blend | Normal (`normal`), Multiply (`multiply`), Screen (`screen`), Overlay (`overlay`), Darken (`darken`), Lighten (`lighten`) | Normal (`normal`) | How the layer mixes with the layers beneath it. |
| Land | structured | empty | The terrains that are dry at high water. |
| Flats | structured | empty | The terrains uncovered at low water. The coast line is then the low-water edge. |
| Sea | text | empty | The terrain that fills everything outside the land and flats. Blank: each hex keeps its own. |
| Looseness | 0 to 1 | 0.5 | How loosely the line follows the painted hexes: 0 keeps close to their steps, 1 sweeps past them. A hex’s centre always stays on its own side. |

References: `source`.
<!-- generated:end -->

## Using it

Paint land and sea on a Freeform layer, select it and choose Layer ▸ Add Coast Layer. The new layer sits just above it and reads it: a smooth line runs between the land and the sea, and both are filled right up to the line. The painted hexes stay as you left them, but the Freeform layer stops filling them itself while the Coast layer shows. Hide or delete the Coast layer and the hexes are back.

Land lists the terrains that are dry. When the layer is added these are all the painted terrains that aren't water, and Sea is the setting's first water terrain, which fills everything else. Set Sea to Each hex's own to keep the colour painted on each sea hex, and leave unpainted sea as paper.

Flats lists terrains uncovered at low water. With any ticked, the coast line moves out to the low-water edge, and the flats keep their own colour between it and the land.

Looseness sets how closely the line follows what you painted. At 0 it hugs the hexes, following their steps with the corners softened. At 1 it runs in long sweeps that pass over single-hex steps. The middle, 0.5, is where a new Coast layer starts. A hex's centre stays on its own side at every setting, so a one-hex island or channel is always there, and a line bends round a centre even when it is loose.

The line follows the map's hand: clean, drawn or scratched. It is drawn in the grid's ink, and only the topmost Coast layer reading a Freeform layer draws. A Freeform layer filled with an image keeps its image, and the Coast layer draws the line alone.

## Examples

<!-- examples:begin — `just examples` rewrites this block; write outside it -->
![On the left, land and sea painted on a Freeform layer. On the right, the same hexes under a Coast layer: a smooth line between them, with the land and the sea filled right up to it.](img/coast-before-after.webp)

*On the left, land and sea painted on a Freeform layer. On the right, the same hexes under a Coast layer: a smooth line between them, with the land and the sea filled right up to it.*
<!-- examples:end -->
