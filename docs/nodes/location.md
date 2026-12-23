---
title: Location
node: location
group: object
summary: "One named place on the map: a hex, its name and what is there."
---

# Location

<!-- generated:begin — preset-docs rewrites this block; write outside it -->
One named place on the map: a hex, its name and what is there.

| Control | Range | Default | What it does |
|---|---|---|---|
| Name | text | Location | Printed beside the marker and in the key. |
| Note | text | empty | A short second line printed under the name: "ford, deep in spring". |
| Description | text | empty | Who holds it, what waits there: for the key and for you. |
| Category | Settlement (`settlement`), Stronghold (`stronghold`), Dungeon (`dungeon`), Ruin (`ruin`), Lair (`lair`), Shrine (`shrine`), Landmark (`landmark`), Other (`other`) | Landmark (`landmark`) | What kind of place it is. |
| Size | 0.5 to 3 | 1 | Its marker and name against the layer's size: 2 for a city among villages. |
| Hexes | structured | empty | Where it is: one hex for a place, several for an area. |
| Visible | on or off | on | Whether the place is drawn. Off, it is gone from the map and the printed key; the other places keep their numbers. |
| Hidden | on or off | off | A secret for the map's owner: dashed and faint in the window, left out of an export. |

References: `icon`.
<!-- generated:end -->

## Using it

A location is one place in a locations layer. Its name prints beside its marker; the note prints as a short second line under it ("ford, deep in spring"). The description is for the key and for you. Category says what kind of place it is.

A place can cover an area, a marsh or a forest. Select it, then shift-click hexes with Add Location to grow it into them, or shift-click one of its own to take it out. An area draws a faint tint inside a dashed edge, with its marker and name in the middle.

A place can have a drawing of its own. Under Icon in the inspector, choose an SVG, or a PNG with a transparent background. It stands on the hex in place of the dot or number, whatever the layer's Marker says, in the hex grid's ink, with the name beside it, and it grows with both Sizes. The drawing's own colours aren't kept. Text in an SVG has to be turned into paths first; blurs and other filters, markers and patterns are refused, and pictures inside an SVG aren't drawn. The campaign holds the file's path, not the file, so keep the drawing with your campaign. When the file can't be read, a dashed box with its name stands in its place, on screen and in an export. The key prints the drawing too, where the number would be.

Each place has an eye at the end of its row in the scene panel, as a layer has. Click it to take one place off the map: its marker, icon and name go, on screen, in an export and in the printed key. The other places keep their numbers.

Hidden makes the place a secret instead: it draws faint, with a dashed ring, so you can see it while you run the game, and an export leaves it out. The other places keep their numbers, so the printed map matches your window.

On a zine page a location is a mark on the map and a line in the key. The number on the map is the number in the key, beside the place's name, its category and its description. A place with an icon of its own has the icon in the key where its number would be; it keeps its number, so the places after it count on as before. On a map with Coordinates on, the key also gives the name of the place's hex before the category, as "C4 · Shrine": for a place that covers several hexes, the one in the highest row, then furthest left. Places on a layer with Numbered off follow the numbered ones, and with Coordinates on they are listed by where they are, row by row down the page; one with an icon sits in that list with its icon, and one without has nothing in the number's place. Name is the place as the players will read it. Description is the line the key prints, so put who holds the place and what waits there in it. Category appears in the key, as "Shrine" or "Lair". Size scales this place's marker and name against the layer's Size, so 2 makes a city stand out among villages, and runs from 0.5 to 3.

A location takes its look from its layer. The layer's Marker, Name style and Face apply to it, and Face follows the map's Face while it stays on Map. Names print in the hex grid's ink. The number comes from the place's order in the scene panel, so changing the order renumbers the key. A place in a layer with Visible off is left out of the printed key as well as the map.

## Recipes

**Clean map.** Name "Harrow Ford", Note "ford, deep in spring", Category Landmark, Size 1, and a one-sentence Description for the key. On its layer, Marker Number and Name style Plain.

**Grimdark map.** Name "The Salt Throne", Category Lair, Size 1.5 so the main threat stands out, and a Description that names what holds it. Mark a secret with Hidden on, so it shows faint in the window and the printed key leaves it out. On its layer, Name style Glow or Label so the names read over dark ground.
