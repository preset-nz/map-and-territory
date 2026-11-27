---
title: Hatch
node: hatch
group: layer
category: painting
summary: "Pen hatching over the hexes painted on a freeform layer: lines, dashes, dots or crosses by terrain."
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
| Ink shade | -0.5 to 0.5 | -0.2 | How far the ink moves from the hex colour: negative is darker, positive lighter. |
| Density | 0.25 to 4 | 1 | How close the marks sit; 1 is the terrain's own spacing, 2 is twice as many. |
| Variation | 0 to 1 | 0.35 | How much each line, cross or dot differs in shade from the next, as if inked one by one: 0 is every mark the same. |
| Hexes taken out | structured | empty | Hexes the Erase tool took out of the hatching; Paint puts them back. Empty hatches every painted hex. |

References: `source`.
<!-- generated:end -->

## Using it

Select the freeform layer you have painted terrain on and choose Layer ▸ Add Hatch Layer. The new layer sits just above it and follows it. The item is off unless a freeform layer is selected. Drawing the marks comes in a later release; for now the layer holds its place and its values.
