---
title: Map
node: map
group: document
category: document
summary: "One hexmap in the campaign: a paper, a hex grid and the layers between them."
thumbnail: img/map-thumb.webp
---

# Map

<!-- generated:begin — preset-docs rewrites this block; write outside it -->
One hexmap in the campaign: a paper, a hex grid and the layers between them.

| Control | Range | Default | What it does |
|---|---|---|---|
| Name | text | empty | What you call the map. |
| Description | text | empty | Notes about this map, such as the region it covers. |
| Layout | Map on top, key below (`map-top`), Map on top, key in two columns (`map-top-2col`), Map on top, key in three columns (`map-top-3col`), Key on top, map below (`map-bottom`), Map alone, key on its own pages (`map-full`), Map on the outer side, key beside it (`map-outer`), Map on the inner side, key beside it (`map-inner`), Map in a band, key below (`map-band`) | Map on top, key below (`map-top`) | Where the map sits on its page and where its key goes. The map keeps its shape; a long key runs on to more pages. A Long map turned to suit a side or band layout, and a Page map alone on a page turned the same way, run off the edge of the page. In a PDF, odd pages are right-hand ones and even pages left-hand, so the outer and inner sides change over with the page. |
| Visible | on or off | on | Whether the map is shown. |
| Face | Condensed (`condensed`), Serif (`serif`), Blackletter (`blackletter`), Marker (`marker`) | Condensed (`condensed`) | The lettering of every title left on Map: a condensed sans in capitals, an old atlas serif, blackletter, or a marker in capitals. |
| Hand | Clean (`clean`), Drawn (`drawn`), Scratched (`scratched`) | Clean (`clean`) | How every title left on Map is drawn: ruled, pen-drawn, or scratched in and gone over twice. |
| Hidden layers | structured | empty | In a view of another map, the layers of that map the view doesn't draw. |

References: `palette`, `base`.
<!-- generated:end -->

## Using it

A map is one sheet of the campaign: a region, a dungeon level, a town. On a zine page it is the picture the reader turns to: one map is printed on one page, with its key of numbered places. Each map holds a paper at the bottom, a hex grid on top, and any layers you add between them. Map ▸ New Map adds one.

Give maps plain names so the list reads like your session notes. A Title layer whose Title is blank prints the map's name, and a map with no name prints "Untitled map" in a faded ink. If a map should look different from the rest, select it and choose a different Setting; the first entry, Campaign's, follows the campaign again.

While a map is on a booklet's page, the page has the Layout instead; see [Page](page.md). Layout puts the map on its page and the key where you choose: below the map, below it in two or three columns, above it, or with the map alone and the key on pages of its own. The map keeps its shape, and the page's size, orientation and margin come from the campaign. A long key runs on to more pages.

Three layouts put a map beside its text: on the outer side of the page, on the inner side, or in a band across the top, with the key in the rest in as many columns as fit. In a PDF the first page is a right-hand one and they alternate from there, so a map on an even page has its outer side on the left; a map exported on its own is on page 1. They are made for the Long shape: a map in portrait for a side, in landscape for a band. Such a map runs off the edges of the page, and so does a Page map alone on a page turned the same way; keep what matters 3 mm in from the edge, which is what gets trimmed on A5. Any other shape, and a Long map turned the wrong way, stays inside the margins. A printed page takes the paper's colour, and its key is set in the grid's ink, or in black or white where that ink would be hard to read.

Face and Hand are the map's sheet style: every title and compass on the map left on Map letters itself in the map's face and is drawn in its hand, so one change restyles the whole sheet. A locations layer follows the map's Face but has no Hand.

### Views

A view is a map that draws another map's layers and adds its own. It is for one place in two states: low tide and high tide, day and night, before and after the fire. Select the map and choose Map ▸ New View of Map.

Shared with the base map, and changed only there: the paper, the hex grid, and every layer and place the base holds. Paint on the base and the view follows. A place keeps one number in every view.

The view's own: its name, the layers and places you add to it, its titles and compass, its Setting and its layout. Until you give it a Setting it follows the base's.

The Scene panel lists a view's whole stack. A base layer's row is greyed, with a link icon: its eye leaves it out of this view and nowhere else, and a double click opens it on the base map. Your own layers move up and down between the base's with the Layer menu. A map with views can't be deleted until they are.

**High tide from one painting.** Give the map a Coast layer with the dry ground under Land and the wet sand under Flats. Choose Map ▸ New View of Map, select the base's Freeform layer in the view and choose Layer ▸ Add Coast Layer. The new coast starts with the same Land, Sea, Cliffs, Looseness and Waves and no Flats, so the flats go under the sea with their stipple, and the shore is exactly the base map's high-water line. The base map keeps its low tide, and painting on it changes both.

## Recipes

**Clean map.** Face Condensed, Hand Clean, Layout Map on top, key below. Leave the Setting on Campaign's, with a muted setting such as Brittle Empire on the campaign.

**Grimdark map.** Setting Doom Forge, Face Blackletter, Hand Scratched, Layout Map on top, key in two columns. The titles and the compass letter themselves in blackletter and are scratched in; the key keeps the map to the top of the page and spreads its entries across two columns.

## Examples

<!-- examples:begin — `just examples` rewrites this block; write outside it -->
![Aspect set to Square, 16:9, 4:3 and 16:10, the 16:9 with Orientation Portrait.](img/map-shapes.webp)

*Aspect set to Square, 16:9, 4:3 and 16:10, the 16:9 with Orientation Portrait.*
<!-- examples:end -->
