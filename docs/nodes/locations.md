---
title: Locations
node: locations
group: layer
category: markers
summary: "Named places on the map, numbered for the key: keeps, wells, fords, lairs."
thumbnail: img/locations-thumb.webp
---

# Locations

<!-- generated:begin — preset-docs rewrites this block; write outside it -->
Named places on the map, numbered for the key: keeps, wells, fords, lairs.

| Control | Range | Default | What it does |
|---|---|---|---|
| Name | text | Locations | What the layer is called in the layer list. |
| Visible | on or off | on | Whether the layer is drawn. |
| Opacity | 0 to 1 | 1 | How much of the layer shows through; 0 hides it, 1 draws it in full. |
| Blend | Normal (`normal`), Multiply (`multiply`), Screen (`screen`), Overlay (`overlay`), Darken (`darken`), Lighten (`lighten`) | Normal (`normal`) | How the layer mixes with the layers beneath it. |
| Marker | Number (`number`), Dot (`dot`), None (`none`) | Number (`number`) | How each location is marked: its number in a ring, a dot, or nothing but its name. |
| Names | on or off | on | Print each location's name beside its marker. |
| Name style | Plain (`plain`), Outline (`outline`), Glow (`glow`), Label (`label`) | Plain (`plain`) | How a name sits on the map: plain ink, outlined in the paper's colour, a soft glow of paper behind it so it reads over dark ground, or on a small paper label. |
| Size | 0.5 to 4 | 1 | How big the markers and names are; 1 fits a hex. |
| Numbered | on or off | on | Count this layer's locations in the map's numbering. Off, they keep their names but take no number. |
| In the Key | on or off | on | List this layer's places in the map's key. Off, they take no entry and no number, for doors, stairs and furniture. |
| Face | Map (`map`), Condensed (`condensed`), Serif (`serif`), Blackletter (`blackletter`), Marker (`marker`) | Map (`map`) | The lettering of the names and numbers. Map follows the map's face. |

References: `above`.
<!-- generated:end -->

## Using it

Layer ▸ Add Locations Layer adds a layer for named places: keeps, wells, fords, lairs. The location tools sit behind one button in the toolbar and in the Tool menu. Press 6 for Add Location and click a hex to put a place there; with no locations layer on the map, the first click makes one. Move Location drags a place to another hex, and Delete Location takes the place you click. Each place lists under its layer in the scene panel, where you select it to name it and write what is there. The arrow beside the layer folds its places away.

Places are numbered for the key, top of the scene panel first, and the numbers run on across every numbered locations layer on the map, so a "Towns" layer and a "Secrets" layer share one count. Turn Numbered off for a layer whose places should keep their names but take no number. Turn In the Key off for a layer of doors, stairs and furniture: its places take no entry and no number, and an icon there covers the grid inside its closed shapes, so no line shows through a bed. Export ▸ Map as PDF… and Campaign as PDF… print the key with the map, under it or on pages of its own by the map's Layout (a [booklet's page](page.md) holds only what fits on it): each place's number, name, category and description, the unnumbered ones last and the hidden ones left out. With the grid's Coordinates on, each place also has its hex's name, and the unnumbered ones are listed by where they are. Marker sets how each place shows: its number in a ring, a dot, or only its name. The names print in the grid's ink, in the map's face unless you pick one. Name style sets how they sit on the map: plain, outlined in the paper's colour, over a soft glow of the paper's colour so they read over dark ground, or on a small paper label.

## Recipes

On a zine page this layer is the numbered marks on the map and the key that goes with them, so the reader can match a number on the page to a line of text.

**Clean map.** Marker Number, Names on, Name style Plain, Size 1, Numbered on, Face Map with the map's Face on Condensed. Small numbered rings in the grid's ink, with plain names beside them.

**Grimdark map.** Marker Number, Names on, Name style Glow, Size 1.2, Face Map with the map's Face on Blackletter. Glow puts a soft halo of the paper's colour behind each name, so it reads over dark terrain. Add a second layer called Secrets, with Numbered off, to keep unnumbered places that you still want named on the map.

**What follows the map.** Names and numbers print in the hex grid's ink, and Outline, Glow and Label take the Paper layer's Colour.

## Examples

<!-- examples:begin — `just examples` rewrites this block; write outside it -->
![Three layers with Marker set to Number, Dot and None, each with three places.](img/locations-markers.webp)

*Three layers with Marker set to Number, Dot and None, each with three places.*

![Name style set to Plain, Outline, Glow and Label, over painted forest.](img/locations-names.webp)

*Name style set to Plain, Outline, Glow and Label, over painted forest.*
<!-- examples:end -->

Over ground the setting marks dark, a marker or icon and its name take the ink on dark, with the glow in the ink ([Setting](palette.md)).
