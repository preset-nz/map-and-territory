---
title: Draw floors and walls
summary: A building or a cave from painted hexes, with a wall round it, doors, water and furniture.
order: 2
---

# Draw floors and walls

A floor plan is two layers. You paint the floor on a **Freeform** layer. A **Terrain Edge** layer above it reads what you painted and draws the wall. To change the shape of a room, repaint the Freeform layer.

## To draw a floor with a wall

1. Choose **Layer ▸ Add Freeform Layer**.
2. In the setting strip under the inspector, click a water terrain. Choose **Fill** (3) and click the map.
3. Click the terrain for the floor. Choose **Paint** (1) and drag out the rooms. Leave a row of water between two rooms that need a wall between them.
4. With the Freeform layer still selected, choose **Layer ▸ Add Terrain Edge Layer**.

![Left, the floor painted in pale hexes on dark water. Right, the same hexes with a Terrain Edge layer above them.](img/floors-wall.webp)

One Terrain Edge layer draws the walls round every floor on its Freeform layer, so four storeys on one sheet need only one.

## To change the rooms

1. Select the **Freeform** layer in the scene panel. The painting tools do nothing while the Terrain Edge layer is selected.
2. Paint floor to push the wall out. Paint water to pull it in.

The wall follows as you paint.

## To choose what counts as floor

Select the Terrain Edge layer. The inspector has a **Floor** box for each terrain in the setting. A ticked terrain is inside the wall. Everything else is outside.

Adding the layer ticks every terrain you have painted so far, except water. When you later paint a room in a new terrain, tick that terrain too.

## To make a door

1. Select the Freeform layer and paint one hex of floor out through the wall, or between two rooms. A passage one hex wide stays open.
2. For a closed door, put a [place with an icon](#to-add-stairs-doors-and-furniture) on that hex, with a bar for its drawing.

## To put water inside the walls

A pool, a sewer, a cistern and a flooded cellar are all made the same way. Two settings decide what a hex looks like:

- **Its terrain's Symbol** decides the marks. Water has waves unless you pick something else: rows of them inside the wall, a few single ones outside.
- **The Floor box** for its terrain decides whether it's inside the wall.

So water inside the walls is a water terrain with its Floor box ticked. It needs to be a different terrain from any water outside, because the box counts for the whole layer.

1. In the setting strip, click a terrain the map doesn't use. If the setting has a lock beside its name, click **Make It Ours** first.
2. Set its **Type** to **Water**, and pick a colour.
3. Select the Freeform layer and paint the pool, or the whole floor, with it.
4. Select the Terrain Edge layer and tick that terrain under **Floor**.

![Left, a flooded cellar and the sea painted in the same dark colour: the cellar can't be seen. Right, with the Terrain Edge layer, the wall shows and rows of waves cross the cellar.](img/floors-flooded.webp)

## To mark any other ground

Rubble, sand, moss and lava work the same way as water.

1. In the setting strip, click the terrain. If the setting has a lock beside its name, click **Make It Ours** first.
2. Set its **Symbol**: Stones, Dots, Tufts or Waves. **None** leaves it bare, which also makes water still.

The symbol belongs to the terrain, so it shows on every map that uses the setting. Only a Terrain Edge layer draws it.

![The same floor three times: strewn with stones, dotted, and with tufts of grass.](img/floors-symbols.webp)

## To add stairs, doors and furniture

Furniture is places with icons, on a Locations layer of its own.

1. Choose **Layer ▸ Add Locations Layer** and name it "Furniture".
2. In the inspector, set **Marker** to **None**, and turn off **Names** and **In the Key**. The printed key then leaves the furniture out.
3. With the layer selected, choose **Add Location** (6) and click a hex.
4. Under **Icon** in the inspector, choose an SVG, or a PNG with a transparent background.
5. Set **Size** until it fits the room. The layer's own **Size** scales all of them together.

Name each place, "bed" or "stairs down", to find it in the scene panel.

## To hide one icon

Click the eye at the end of its row in the scene panel. The bed goes from the map, the export and the key. Click the eye again to bring it back.

![Left, a room with a table, a chair, a bed and a stove. Right, the table and the bed hidden.](img/floors-hide.webp)

The eye on the Furniture layer hides all of it. **Hidden**, in a place's inspector, is for secrets: the icon stays in your window, faint, and an export leaves it out.

## See also

- [Terrain Edge](../nodes/terrain-edge.md)
- [Freeform](../nodes/freeform.md)
- [Locations](../nodes/locations.md) and [Location](../nodes/location.md)
- [Setting](../nodes/palette.md)
