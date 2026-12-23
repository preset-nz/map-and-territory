---
title: Page
node: page
group: document
summary: "One page of a booklet: the cover, a page between or the back, any of which may show a map."
---

# Page

<!-- generated:begin — preset-docs rewrites this block; write outside it -->
One page of a booklet: the cover, a page between or the back, any of which may show a map.

| Control | Range | Default | What it does |
|---|---|---|---|
| Name | text | Page | What you call the page. |
| Layout | Map on top, key below (`map-top`), Map on top, key in two columns (`map-top-2col`), Map on top, key in three columns (`map-top-3col`), Key on top, map below (`map-bottom`), Map alone, key on its own pages (`map-full`), Map on the outer side, key beside it (`map-outer`), Map on the inner side, key beside it (`map-inner`), Map in a band, key below (`map-band`) | Map on top, key below (`map-top`) | Where this page's map sits and where its key goes. It starts as the map's own layout when the map is put on the page. In a PDF, odd pages are right-hand ones and even pages left-hand, so the outer and inner sides change over with the page. |

References: `map`.
<!-- generated:end -->

## Using it

A page belongs to a booklet. On a zine it fixes where each map sits in the running order: the cover first, the back last, and the pages between; any page can show a map. Set the campaign's Booklet to Spine booklet or Stapled pages and it gets a cover, a page for each map in order, and a back. A spine booklet goes in fours, so Map ▸ Add Pages adds four; stapled pages add one, or two when Double-sided is on. Each page shows at most one map, and a map sits on one page only. Set Booklet back to None and the campaign is a collection of maps again; the pages stay in the file for when you choose a booklet again.

The scene panel lists the pages in order, with each page's map under it, and the maps on no page under Not on a page. Right-click a page and choose Map to put one of those maps on it, or No Map to take it off. You can also drag a map from Not on a page onto a page; a map already on that page goes back to Not on a page. A page with no map is shown as Intentionally left blank.

View ▸ Booklet (Cmd-2) shows the selected page as it prints: the paper at its size, the map where the page's layout and side put it, the key as text, and a blank page blank. Select a map, or a layer or place on it, and its page shows; a map on no page says so, since it doesn't print. Under the page are its name, its number, its side and how many places don't fit. A page that bleeds is shown trimmed. Nothing is painted here, and switching changes nothing in the file or in Undo. View ▸ Map (Cmd-1) goes back to painting; a collection of maps has only that.

Layout is the page's while it has a map, and the map's own Layout is out of the way until the map comes off. A page starts with its map's layout, and takes it again when you set Booklet from None; taking the map off leaves the map's layout as it was. Rename a page for the room or region it holds, since Cover and Back are the names the first and last start with.

File ▸ Export ▸ Booklet as PDF… writes one PDF page to each page of the booklet, in their order, so the cover is a right-hand page and a map on the outer or inner side turns by the side its page is on. A page with a map prints it in the page's layout with its key; a page without one is blank, in the paper colour of the first map in the booklet. A map on no page isn't printed. A page never runs on to a second one, which would move every page after it: the key stops at the last whole place that fits, and Map alone, key on its own pages, has no room for a key at all. The export's notice says which maps and which keys were left out. The PDF's pages are in reading order, two sides of no sheet: ordering them for folding is the printer's booklet setting.

A booklet always keeps its cover, two pages and its back, in whole steps: deleting a page that would leave a spine booklet short of a four is refused, and pages aren't duplicated, since Add Pages adds the step. Turning Double-sided on adds a page when the count is odd.

## Recipes

**Clean booklet.** Campaign: Booklet Spine booklet, Page size A5, Page orientation Portrait, Page margin 10 mm. Eight pages is a cover, six between and a back, in two steps of four. Put one map on each inner page, in the order the reader meets them.

**Grimdark zine.** Campaign: Booklet Stapled pages, Double-sided off, Page margin 6 mm. Map ▸ Add Pages adds one page at a time. Name the inner pages for the places they hold, such as Blood Mires or The Salt Throne.
