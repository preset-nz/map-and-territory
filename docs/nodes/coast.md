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
| Cliffs | text | empty | The terrain that drops to the water: hachures where the coast runs past it. Blank: every shore is a beach. |
| Looseness | 0 to 1 | 0.5 | How loosely the line follows the painted hexes: 0 keeps close to their steps, 1 sweeps past them. A hex’s centre always stays on its own side. |
| Waves | Ripples (`ripple`), None (`none`) | Ripples (`ripple`) | The lines out to sea, following the coast and fading as they go. |

References: `above`, `source`.
<!-- generated:end -->

## Using it

Paint land and sea on a Freeform layer, select it and choose Layer ▸ Add Coast Layer. The new layer sits just above it and reads it: a smooth line runs between the land and the sea, and both are filled right up to the line. The painted hexes stay as you left them, but the Freeform layer stops filling them itself while the Coast layer shows. Hide or delete the Coast layer and the hexes are back.

Land lists the terrains that are dry. When the layer is added these are all the painted terrains that aren't water, and Sea is the setting's first water terrain, which fills everything else. Set Sea to Each hex's own to keep the colour painted on each sea hex, and leave unpainted sea as paper.

Flats lists terrains uncovered at low water. With any ticked, the coast line moves out to the low-water edge, and the flats keep their own colour between it and the land.

Looseness sets how closely the line follows what you painted. At 0 it hugs the hexes, following their steps with the corners softened. At 1 it runs in long sweeps that pass over single-hex steps. The middle, 0.5, is where a new Coast layer starts. A hex's centre stays on its own side at every setting, so a one-hex island or channel is always there, and a line bends round a centre even when it is loose.

Waves sets the lines out to sea. Ripples, what a new Coast layer starts with, are four lines that follow the coast, each fainter than the one before. They end where there is no room for them, so a narrow channel or a small cove has fewer. With flats ticked the wet sand between high and low water is drawn too: a fine line at high water and two broken lines between it and the coast, wherever the two are more than half a hex apart. Both are drawn in the grid's ink, with the coast line and over any hatching.

Cliffs names one terrain that drops straight to the water; blank, which a new Coast layer starts with, every shore is a beach. Where that terrain is what lies behind the coast, short tapered strokes run down to the water: thick at the top, fine at the bottom, longer and heavier on faces turned away from the sun, which is always in the west. They die away at both ends of a run, so a cliff passes into the beach beside it. The cliff terrain counts as land whether or not it is ticked under Land. With flats at its foot, the strokes run down to the high-water line.

The line follows the map's hand: clean, drawn or scratched. It is drawn in the grid's ink, and only the topmost Coast layer reading a Freeform layer draws. A Freeform layer filled with an image keeps its image, and the Coast layer draws the line alone.

In a view of a map, a Coast layer added on one of the base map's Freeform layers replaces the base's coast there and leaves the base map as it was.

## Examples

<!-- examples:begin — `just examples` rewrites this block; write outside it -->
![On the left, land and sea painted on a Freeform layer. On the right, the same hexes under a Coast layer: a smooth line between them, with the land and the sea filled right up to it.](img/coast-before-after.webp)

*On the left, land and sea painted on a Freeform layer. On the right, the same hexes under a Coast layer: a smooth line between them, with the land and the sea filled right up to it.*
<!-- examples:end -->

Over ground the setting marks dark, the waves and ripples take the ink on dark. The coast line itself keeps the ink ([Setting](palette.md)).
