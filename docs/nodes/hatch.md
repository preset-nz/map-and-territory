---
title: Hatch
node: hatch
group: layer
category: painting
summary: "Pen hatching over the hexes painted on a freeform layer: lines, dashes, dots or crosses by terrain."
thumbnail: img/hatch-thumb.webp
---

# Hatch

<!-- generated:begin — preset-docs rewrites this block; write outside it -->
Pen hatching over the hexes painted on a freeform layer: lines, dashes, dots or crosses by terrain.

| Control | Range | Default | What it does |
|---|---|---|---|
| Name | text | Hatch | What the layer is called in the layer list. |
| Visible | on or off | on | Whether the layer is drawn. |
| Opacity | 0 to 1 | 1 | How much of the layer shows through; 0 hides it, 1 draws it in full. |
| Blend | Normal (`normal`), Multiply (`multiply`), Screen (`screen`), Overlay (`overlay`), Darken (`darken`), Lighten (`lighten`) | Normal (`normal`) | How the layer mixes with the layers beneath it. |
| Ink | Hex colour (`hex`), Grid ink (`grid`) | Hex colour (`hex`) | What colour the marks are: each hex's own colour, moved by Ink shade, or the grid's ink, as the title and compass print in. |
| Ink shade | -0.5 to 0.5 | -0.2 | How far the ink moves from the hex colour: negative is darker, positive lighter. Applies when Ink is Hex colour. |
| Density | 0.25 to 4 | 1 | How close the marks sit; 1 is the terrain's own spacing, 2 is twice as many. |
| Variation | 0 to 1 | 0.5 | How much each line, cross or dot differs in shade from the next, as if inked one by one: 0 is every mark the same. |
| Hexes taken out | structured | empty | Hexes the Erase tool took out of the hatching; Paint puts them back. Empty hatches every painted hex. |

References: `above`, `source`.
<!-- generated:end -->

## Using it

Select the Freeform layer you have painted terrain on and choose Layer ▸ Add Hatch Layer. The new layer sits just above it and follows it: every painted hex is hatched, including hexes you paint later.

A Hex Noise layer in Paint mode can be the source too, and the Hatch layer hatches the hexes the noise covers in the terrain it paints. Change the noise's Seed, Frequency, Minimum or Maximum and the hatching follows. A Hex Noise layer in Shape mode is a source too, and the Hatch layer shades with it: every hex the noise covers gets diagonal lines, dense where the noise draws dark and sparse where it draws light, so the marks fade out as the grey does. Intensity changes how dark the noise is, and so how dense the shading. With Ink set to Hex colour the marks take the hex's grey, moved by Ink shade; with Grid ink they take the grid's ink.

Each terrain gets marks by its base type. Water takes horizontal lines, plains short dashes, forest dots, hills diagonal lines and mountains crosses. Terrains that share a base type turn their lines a few degrees apart, so they tell apart. The marks run on across hex edges and stop whole at the edge of an area.

Where a Coast layer reads the same Freeform layer, the marks follow the coast instead of the hexes: each terrain's marks run right up to the line and stop there, flats keep theirs to the low-water line, and the line is drawn over them. The sea the coast fills is marked as sea, painted or not. A Hatch layer added after the Coast layer goes above it. Hide or delete the Coast layer and the marks follow the hexes again.

Where the colour goes depends on the Freeform layer. While it shows, its colour stays behind the marks and the marks are a shade of it, set by Ink shade. Hide it and only the marks are drawn, in the terrain's colour, with the paper or the layer below showing between them.

Set Ink to Grid ink to draw every mark in the grid's colour, the one the title and compass print in. Ink shade then has no effect, and Variation still lightens or darkens each mark; on a near-black grid ink the marks vary lighter, so they don't all go to black.

To hatch fewer hexes, select the Hatch layer and use the Erase tool to take hexes out. The Paint tool puts them back. A hex taken out stays out if the Freeform layer is painted there later.

Layer ▸ Disconnect Hatch Layer copies the source's hexes into the Hatch layer and ends the link. It is off while the source is a Hex Noise layer in Shape mode: a Hatch layer's own hexes hold a terrain and a colour, not a tone, so there is nothing to copy the shading into. After that, painting, hiding or deleting the Freeform layer, or changing the noise, leaves the marks as they were.

The link shows at the foot of the scene panel, in a Hatching section for the map you're on: each Hatch layer with its source under it, joined by a line. With several maps the heading names the map. The two buttons at the end of the heading switch to By source, which lists each source once with its Hatch layers under it. Hovering a Hatch layer's row in the list says which layer it hatches. The Source field, first in the Hatch layer's panel, names the source too. Pick another layer there to follow it instead, or to link a disconnected layer again; the hexes the layer copied in are dropped and the ones you took out stay out. A disconnected layer shows None, which is not offered once it is linked.

## Examples

<!-- examples:begin — `just examples` rewrites this block; write outside it -->
![A Hatch layer over a Freeform layer. On the left the Freeform layer shows, with its colour behind the marks. In the middle it is hidden, and the colour is in the marks. On the right it is hidden and Ink is Grid ink: every mark is the grid's colour.](img/hatch-looks.webp)

*A Hatch layer over a Freeform layer. On the left the Freeform layer shows, with its colour behind the marks. In the middle it is hidden, and the colour is in the marks. On the right it is hidden and Ink is Grid ink: every mark is the grid's colour.*
<!-- examples:end -->
