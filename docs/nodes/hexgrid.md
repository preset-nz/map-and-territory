---
title: Hex Grid
node: hexgrid
group: layer
category: grid
summary: The hex grid drawn over the map, and the grid every other layer is laid out on.
thumbnail: img/hexgrid-thumb.webp
---

# Hex Grid

<!-- generated:begin — preset-docs rewrites this block; write outside it -->
The hex grid drawn over the map, and the grid every other layer is laid out on.

| Control | Range | Default | What it does |
|---|---|---|---|
| Name | text | Hex Grid | What the layer is called in the layer list. |
| Visible | on or off | on | Whether the grid lines are drawn. |
| Opacity | 0 to 1 | 1 | How much of the grid shows through; 0 hides it, 1 draws it in full. |
| Blend | Normal (`normal`), Multiply (`multiply`), Screen (`screen`), Overlay (`overlay`), Darken (`darken`), Lighten (`lighten`) | Normal (`normal`) | How the grid mixes with the layers beneath it. |
| Hex size | 8 px to 120 px, or more | 24 px | The radius of one hex, from its centre to a corner. |
| Orientation | Pointy-top (`pointy`), Flat-top (`flat`) | Pointy-top (`pointy`) | Which way the hexes sit: a corner up, or a flat edge up. |
| Line colour | colour | #000000 | The colour of the grid lines when the setting's isn't used. |
| Setting colour | on or off | on | Draw the lines in the setting's grid line colour instead of the colour above. |
| Line strength | 0 to 1 | 1 | How solid the grid lines are, on top of the layer's opacity. |
| Line width | 1 px to 8 px, or more | 1 px | How thick the grid lines are. |
| Hairline | on or off | off | Always the thinnest line the output can draw: one screen pixel at any zoom, one pixel of the 300 dpi export on paper. Line width and width noise don't apply. |
| Line style | Solid (`solid`), Dashed (`dashed`), Dotted (`dotted`), Dash-dot (`dash-dot`) | Solid (`solid`) | Whether the grid lines are unbroken, dashed, dotted, or dashes and dots in turn. |
| Dash length | 1 to 20, or more | 4 | How long each dash is, in line widths. Each edge stretches the pattern slightly so it fits whole repeats. |
| Gap length | 0.5 to 20, or more | 2 | The empty space between dashes and dots, in line widths. |
| Seed | text | grid | The text the grid's misregistration and corner jitter grow from; the same seed always gives the same grid. |
| Misregistration | 0 px to 12 px, or more | 0 px | How far the whole grid sits off the paper, as if printed out of register. The seed picks the direction. |
| Corner jitter | 0 px to 8 px, or more | 0 px | How far each corner of the grid wanders from its place, up to this distance. The lines stay joined but go irregular. |
| Width noise | 0 to 1 | 0 | How much the line swells and thins along its length, like a pen with uneven pressure. At 1 it goes from almost nothing to double its width. Solid lines only. |
| Noise scale | 2 px to 200 px, or more | 24 px | The length of one swell along the line. Solid lines only. |
| Join at corners | on or off | on | Make the lines that meet at a corner the same width there, so they join cleanly. Off, each line has its own swells and widths jump at corners. Solid lines only. |
| Ink noise | 0 to 1 | 0 | How uneven the ink is: patches where the line is stronger and weaker, with a fine grain over them, like a print with uneven ink. It never goes lighter than the line's colour at full strength, and some ink always remains. |
| Ink scale | 4 px to 400 px, or more | 40 px | The size of one patch of stronger or weaker ink. |
| Coordinates | None (`none`), In every hex (`cells`), On the border (`edges`), Both (`both`) | None (`none`) | Whether the map prints its hexes' names: in every hex, as letters and numbers on a border round the map, or both. The border covers the map's outer strip and moves nothing. |
| Naming | Letter and number (C4) (`chess`), Numbers (0304) (`numeric`) | Letter and number (C4) (`chess`) | How hexes are named: a letter for the column and a number for the row (C4), or two numbers together (0304). |
| First column | 1 to 999 | 1 | The number of the leftmost column; 3 makes it C. A map that carries on from another starts where that one stopped. |
| First row | 1 to 999 | 1 | The number of the first row: the top one, or the bottom one when rows count up. |
| Count rows from | Top (`top`), Bottom (`bottom`) | Top (`top`) | Whether row numbers run down the map from the top, or up it from the bottom. |
| Label every | 1 to 10 | 1 | Which columns and rows the border labels: 1 labels each, 5 every fifth. Names in the hexes are all printed. |
<!-- generated:end -->

## Using it

The hex grid sits on top of every other layer and sets the size and orientation of the hexes that Hex Noise, Freeform and Outline are laid out on. There is always exactly one, and it can't be deleted or duplicated.

Sizes are in the paper's pixels, which scale with the window and the export, so the same map shows the same hexes and line weights everywhere. Change Hex size to make the map coarser or finer. Pointy-top and flat-top change how every hex is laid out, so choose before you start painting. By default the lines take the setting's grid line colour; turn off Setting colour to use your own. A low Line strength keeps the grid in the background. Hairline draws the thinnest line the output can: one pixel on screen however far you zoom, and one pixel of the 300 dpi export on paper. Line width and the width noise fields are greyed out while it is on; dashes, misregistration, jitter and ink noise still do. Line style turns the lines dashed, dotted or dash-dot; Dash length and Gap length are in line widths, so a thicker line keeps the same rhythm. Seed, Misregistration and Corner jitter make the grid look printed by hand: Misregistration slides the whole grid off the paper by that many pixels, in a direction the seed picks, and Corner jitter moves every corner by up to that many pixels so the lines stay joined but go irregular. The same seed always gives the same grid. Width noise makes a solid line swell and thin along its length, like a pen with uneven pressure: at 1 it goes from almost nothing to double its width, and never breaks. Noise scale is the length of one swell. With Join at corners on, the lines meeting at a corner are the same width there; off, each line has its own swells and widths jump at corners. Width noise draws solid lines only and follows the grid's seed, misregistration and jitter. Ink noise makes the ink itself uneven, like a print with too little ink in places: the line stays the same colour but is stronger in some patches and weaker in others, with a fine grain over them. Ink scale is the size of a patch. It works with every line style, never lightens the line past its colour, always leaves some ink, and follows the grid's seed and misregistration.

Coordinates says where the map prints its hexes' names, so a place at the table is "C4": In every hex prints the name in the top of each one, On the border puts the column letters along the top and bottom and the row numbers down both sides, and Both does both. A hex has the same name whichever you pick. Naming picks a letter and a number (C4) or numbers (0304). Names take the map's face and the grid line's colour, muted; they stay as strong as they are when Line strength goes down, and fade with the layer's Opacity. Where the paper's edge would cut a name in two, or a place's icon would run into it, the name is left out. Zoomed far out, where the letters would be specks, the window leaves them out; an export always prints them. The status bar says the name of the hex you point at, whether or not the names are printed. With names printed, in the hexes or on the border, the printed key gives each place its hex's name too, as "C4 · Shrine".

The border is a strip in the paper's colour with a thin line inside it, drawn over the outer edge of the map, so choosing it moves no hex, painting or place. On a shape made to be trimmed it starts at the trim. It covers the other layers' drawing; places are drawn on top of it, and a place's name near the edge turns to the other side of its marker. The title and compass stay inside it. The letters take the map's face and the grid line's colour at full strength, and the strip stays solid whatever the grid's Opacity and Blend; hiding the layer hides it. Where hexes are half a hex apart, the labels on one side stand by the hexes next to that side. A column or row whose label would fall in a corner has none, so a border can start at B. Label every skips columns and rows: 5 labels the first, the sixth and so on; labels that would run into each other are thinned out too. On a map with a Terrain Edge layer the border labels every column and row of the paper, whatever the floor covers. A view of a map takes its base's border.

First column and First row set where counting starts, for a map that carries on from another: with First column 3 the leftmost column is C. With Count rows from set to Bottom, rows count up the page and First row names the bottom one. On a flat-top grid every other column sits half a hex lower, so column A may not reach the first or the last row. To carry a second map on, take its First row from the highest row name anywhere on the first map, not from the top of column A.

## Recipes

**Clean map.** Hex size 24, Line width 1, Line strength 0.6, Line style Solid, Setting colour on, and every noise field at 0. A thin, even grid that sits back behind the terrain.

**Grimdark map.** Line width 2, Line strength 0.9, Misregistration 3, Corner jitter 1.5, Width noise 0.4, Noise scale 30, Ink noise 0.6, Ink scale 60. The grid sits slightly off the paper, its corners wander, the line swells and thins, and the ink goes patchy, as a cheap print would. Change Seed to move the wander without changing its amount. Keep Line style Solid, since Width noise draws solid lines only.

**What follows the map.** With Setting colour on, the lines take the grid line colour of the campaign's or the map's setting. That colour is the ink of every Title, Compass and location name on the map, so changing the grid's ink recolours them with it.

## Examples

<!-- examples:begin — `just examples` rewrites this block; write outside it -->
![The grid with Hex size 40 and everything else at its default.](img/hexgrid-clean.webp)

*The grid with Hex size 40 and everything else at its default.*

![Line width 2, Misregistration 3, Corner jitter 2, Width noise 0.6 and Ink noise 0.4: a grid inked by hand.](img/hexgrid-rough.webp)

*Line width 2, Misregistration 3, Corner jitter 2, Width noise 0.6 and Ink noise 0.4: a grid inked by hand.*
<!-- examples:end -->

On a map with a [Terrain Edge](terrain-edge.md) layer showing, the lines and the names keep to its floor.

Over ground the setting marks dark, the grid and hex names take the setting's ink on dark ([Setting](palette.md)).
