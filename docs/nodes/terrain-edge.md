---
title: Terrain Edge
node: terrain-edge
group: layer
category: painting
summary: A heavy wall round painted floor, on a pale band over whatever is painted outside.
thumbnail: img/terrain-edge-thumb.webp
---

# Terrain Edge

<!-- generated:begin — preset-docs rewrites this block; write outside it -->
A heavy wall round painted floor, on a pale band over whatever is painted outside.

| Control | Range | Default | What it does |
|---|---|---|---|
| Name | text | Terrain Edge | What the layer is called in the layer list. |
| Visible | on or off | on | Whether the layer is drawn. |
| Opacity | 0 to 1 | 1 | How much of the layer shows through; 0 hides it, 1 draws it in full. |
| Blend | Normal (`normal`), Multiply (`multiply`), Screen (`screen`), Overlay (`overlay`), Darken (`darken`), Lighten (`lighten`) | Normal (`normal`) | How the layer mixes with the layers beneath it. |
| Floor | structured | empty | The terrains inside the wall. The rest of the source layer lies outside it. |

References: `above`, `source`.
<!-- generated:end -->

## Using it

Paint the floor of a building or a cave on a Freeform layer, with water or anything else round it, select the layer and choose Layer ▸ Add Terrain Edge Layer. The new layer sits just above it and reads it: a heavy wall runs round the floor, on a band of the paper’s colour that keeps it clear of what is painted outside. The floor keeps its painted colours. The painted hexes stay as you left them, but the Freeform layer stops filling them itself while the Terrain Edge layer shows.

Floor lists the terrains inside the wall. When the layer is added these are all the painted terrains that aren't water.

Each terrain is drawn with its Symbol: waves, stones, dots, tufts or none. Inside the wall the symbol covers the floor, leaving room for the hex names; outside there are a few, none on the band. You set it beside the terrain's Type in the setting strip, and it holds for every map that uses the setting. Left at By type, water gets waves and every other terrain nothing. A setting with a lock needs Make It Ours first. The marks are drawn in the grid's ink, and in the setting's ink on dark over terrains it marks as dark.

While a Terrain Edge layer shows, the hex grid's lines stop at the inner side of its wall and hex names print only in floor hexes; a name the wall would cover moves in to clear it. With more than one, the grid covers all their floors.

A door is one hex painted out through the wall. A passage one hex wide stays open, and a hex's centre always stays on its own side of the wall.

The wall is hachured on its outer side, so it reads as cut into rock: short tapered strokes that start on the wall and point out into the band, a few of them long. They are longer and heavier on faces turned away from the sun, which is always in the west, and shorter or left out where they would crowd, as in an inside corner.

The wall follows the map's hand. A clean one is smooth; the drawn and scratched hands lay it in uneven stone. The wall and its hachures are drawn in the grid's ink, and their weight and the band's width follow the hex size.

[Draw floors and walls](../guides/floors-and-walls.md) goes through a whole floor plan, from the painted hexes to the furniture.

A Freeform layer shows one Coast or Terrain Edge layer at a time: the topmost one reading it. A Hatch layer above a Terrain Edge marks what is outside and leaves the band clear.

## Examples

<!-- examples:begin — `just examples` rewrites this block; write outside it -->
![On the left, two rooms with a passage and a door one hex wide, under a Terrain Edge layer: a heavy wall round the floor, hachured into a pale band. On the right, the same hexes as painted on the Freeform layer.](img/terrain-edge-before-after.webp)

*On the left, two rooms with a passage and a door one hex wide, under a Terrain Edge layer: a heavy wall round the floor, hachured into a pale band. On the right, the same hexes as painted on the Freeform layer.*
<!-- examples:end -->
