//! Locations (epic 28, first slice): named places on a map. A `locations` layer holds
//! `location` nodes, listed in its stored order `locations` (the webview mirror has no
//! parent-to-children lookup, as with freeform's chunks). A location's number is its place in
//! that order, counted across the map's numbered locations layers by the frame projection, so
//! it is never stored and reordering renumbers.
//!
//! The key ([`key`]) lists a map's places by number for a print ([`Key::printable`] leaves
//! out the hidden). [`places`] numbers them, once: the key reads it, and so does the
//! `Derived` projection the window gets (`derived.rs`). On a map that prints its hexes' names
//! each place in the key carries one (epic 38), and the unnumbered ones are listed by it.
//!
//! Commands: `location.set-icon` gives a place a drawing of its own (epic 39, `icon.rs`);
//! `locations.add` puts a location on a hex; `locations.hex` grows a location into
//! a hex or shrinks it out of one, so a place can cover an area; `locations.move` shifts all
//! its hexes by a step, so an area keeps its shape. Renaming, editing and deleting are the
//! generic `value.set`, `node.rename` and `edit.delete`. The location's check keeps its hexes
//! non-empty and distinct however they are set.

use rhizome_core::{Edit, Node, NodeId, Ref, Value};
use rhizome_pom::{payload, Commands, Document, Error, Outcome};
use serde::Deserialize;
use serde_json::json;

use super::commands::next_name;
use super::kinds::LOCATION_CATEGORY_LABELS;
use super::views;
use super::{coords, icon, texture, MapAndTerritory};

type Doc = Document<MapAndTerritory>;

/// The stored order on a locations layer that lists its locations, top first in the key.
pub const LOCATIONS: &str = "locations";
/// The base of a location's auto name ("Location 01").
pub const LOCATION_BASE: &str = "Location";

/// One place in a map's key.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyEntry {
    /// None in a layer that isn't numbered.
    pub number: Option<u32>,
    pub name: String,
    /// The category's name ("Shrine").
    pub category: String,
    /// The name of its hex ("C4"), on a map that prints them: an area's first in reading
    /// order. None when no hex of it has one.
    pub at: Option<String>,
    pub description: String,
    /// The path of the place's own drawing (epic 39), as written; a print sets it where the
    /// number would be.
    pub icon: Option<String>,
    /// Marked hidden, switched off, or in a layer that is: the window may show it, a print
    /// leaves it out.
    pub hidden: bool,
}

/// A map's key: every place, numbered layers first in their numbering, then the rest. The
/// rest run in the layers' order, or on a map that prints its hexes' names by where they are,
/// row by row down the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    /// The map's name, for the page's heading.
    pub map: String,
    pub entries: Vec<KeyEntry>,
}

impl Key {
    /// The places a print shows, in key order: hidden ones are the owner's secrets and stay out.
    pub fn printable(&self) -> impl Iterator<Item = &KeyEntry> {
        self.entries.iter().filter(|e| !e.hidden)
    }
}

fn text(n: &Node<'_>, key: &str) -> String {
    match n.value(key) {
        Some(Value::Text(t) | Value::Choice(t)) => t,
        _ => String::new(),
    }
}

/// Whether a locations layer's places are in the map's key. Out of it, they take no number.
fn listed(layer: &Node<'_>) -> bool {
    !matches!(layer.value("listed"), Some(Value::Bool(false)))
}

/// One place with the layer it is in and its number.
pub struct Placed<'a> {
    pub layer: Node<'a>,
    pub place: Node<'a>,
    /// None in a layer that isn't numbered.
    pub number: Option<u32>,
}

/// The places a map draws, in key order: numbered ones by number, then those of layers that
/// aren't numbered, top of the stack first. A place has one number on every map that draws it:
/// numbers run down the numbered layers of the plain map, each layer's places in its
/// `locations` order, and each view's own layers carry on from its base, so a layer a view
/// hides leaves a gap. The one place this rule is written.
pub fn places<'a>(map: &Node<'a>) -> Vec<Placed<'a>> {
    let locations = |map: &Node<'a>| {
        views::stack(map)
            .into_iter()
            .rev()
            .filter(|n| n.type_name() == "locations")
    };
    let numbered =
        |l: &Node<'_>| !matches!(l.value("numbered"), Some(Value::Bool(false))) && listed(l);
    let drawn: Vec<Node<'a>> = locations(map).collect();
    let mut next = 1;
    let mut out = Vec::new();
    for owner in views::chain(map).into_iter().rev() {
        let own = locations(&owner).filter(|l| l.parent().is_some_and(|p| p.id() == owner.id()));
        for layer in own.filter(numbered) {
            let shown = drawn.iter().any(|d| d.id() == layer.id());
            for place in layer.order(LOCATIONS) {
                if shown {
                    out.push(Placed {
                        layer,
                        place,
                        number: Some(next),
                    });
                }
                next += 1;
            }
        }
    }
    for layer in drawn.iter().filter(|l| !numbered(l)) {
        out.extend(layer.order(LOCATIONS).into_iter().map(|place| Placed {
            layer: *layer,
            place,
            number: None,
        }));
    }
    out
}

/// The key of the map at `map`, or None when there is no map there.
pub fn key(d: &Doc, map: &str) -> Option<Key> {
    let map = d.tree().at(map).filter(|n| n.type_name() == "map")?;
    let off =
        |n: &Node<'_>, key: &str, on: bool| matches!(n.value(key), Some(Value::Bool(b)) if b != on);
    let grid = coords::Grid::of(&map);
    let printed = coords::printed(&map);
    let naming = printed.then(|| coords::Naming::of(&grid)).flatten();
    let mut entries: Vec<((i32, i32), KeyEntry)> = places(&map)
        .into_iter()
        .filter(|p| listed(&p.layer))
        .map(
            |Placed {
                 layer,
                 place,
                 number,
             }| {
                let mut hexes = hexes_of(&place);
                hexes.sort_by_key(|&(q, r)| coords::reading(q, r, grid.flat));
                // the hex the key names, else the first: where an unnumbered place is listed
                let named = naming.as_ref().and_then(|n| {
                    hexes
                        .iter()
                        .find_map(|&(q, r)| Some(((q, r), n.hex(q, r)?)))
                });
                let stands = named
                    .as_ref()
                    .map(|(hex, _)| *hex)
                    .or_else(|| hexes.first().copied())
                    .map_or((0, 0), |(q, r)| coords::reading(q, r, grid.flat));
                let category = text(&place, "category");
                let entry = KeyEntry {
                    number,
                    name: text(&place, "name"),
                    category: LOCATION_CATEGORY_LABELS
                        .iter()
                        .find(|(id, _)| *id == category)
                        .map_or(category.clone(), |(_, label)| (*label).to_string()),
                    at: named.map(|(_, name)| name),
                    description: text(&place, "description"),
                    icon: place.reference("icon").and_then(|r| r.file.clone()),
                    hidden: off(&place, "hidden", false)
                        || off(&place, "visible", true)
                        || off(&layer, "visible", true),
                };
                (stands, entry)
            },
        )
        .collect();
    if printed {
        // numbered places come first and keep their order
        let rest = entries.partition_point(|(_, e)| e.number.is_some());
        entries[rest..].sort_by_key(|(stands, _)| *stands);
    }
    let entries = entries.into_iter().map(|(_, e)| e).collect();
    Some(Key {
        map: text(&map, "name"),
        entries,
    })
}

#[derive(Deserialize)]
struct AddArgs {
    at: String,
    q: i64,
    r: i64,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct HexArgs {
    at: String,
    q: i64,
    r: i64,
}

#[derive(Deserialize)]
struct MoveArgs {
    at: String,
    /// The step, in axial hexes.
    dq: i64,
    dr: i64,
}

#[derive(Deserialize)]
struct IconArgs {
    at: String,
    /// The path as written; `null` clears the icon.
    file: Option<String>,
}

/// Sets or clears a place's icon, one undo step. The file is checked first, and its path is
/// kept as written (family requirement "No embedded assets").
fn set_icon(d: &mut Doc, a: IconArgs) -> rhizome_pom::Result<Outcome> {
    let (id, _) = location(d, &a.at)?;
    let Some(file) = a.file else {
        return Ok(Outcome::from(
            d.edit("Clear Icon", |tx| tx.clear_ref(id, "icon"))?.1,
        ));
    };
    let on_disk = texture::resolve(d.path(), &file).ok_or_else(|| {
        Error::Payload("save the campaign first, or choose the icon by its full path".into())
    })?;
    icon::mask_file(&on_disk).map_err(Error::Payload)?;
    Ok(Outcome::from(
        d.edit("Set Icon", |tx| tx.set_ref(id, "icon", Ref::file(file)))?
            .1,
    ))
}

/// A location lives only under a locations layer, on at least one hex, each hex once.
pub fn check_location(n: &Node<'_>) -> Result<(), String> {
    match n.parent() {
        Some(p) if p.type_name() == "locations" => {}
        _ => return Err("a location goes in a locations layer".into()),
    }
    let hexes = hexes_of(n);
    if hexes.is_empty() {
        return Err("a location is on at least one hex".into());
    }
    let mut seen = hexes.clone();
    seen.sort_unstable();
    seen.dedup();
    if seen.len() != hexes.len() {
        return Err("a location covers each hex once".into());
    }
    Ok(())
}

/// A location's hexes, in stored order.
fn hexes_of(n: &Node<'_>) -> Vec<(i64, i64)> {
    match n.value("hexes") {
        Some(Value::Shaped(v)) => v
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|h| Some((h.get("q")?.as_i64()?, h.get("r")?.as_i64()?)))
            .collect(),
        _ => Vec::new(),
    }
}

fn hexes_value(hexes: &[(i64, i64)]) -> Value {
    Value::Shaped(json!(hexes
        .iter()
        .map(|&(q, r)| json!({ "q": q, "r": r }))
        .collect::<Vec<_>>()))
}

fn locations_id(d: &Doc, at: &str) -> Result<NodeId, Error> {
    match d.tree().at(at) {
        Some(n) if n.type_name() == "locations" => Ok(n.id()),
        _ => Err(Error::Payload(format!("{at} isn't a locations layer"))),
    }
}

/// The location at `at` and its hexes, in stored order.
fn location(d: &Doc, at: &str) -> Result<(NodeId, Vec<(i64, i64)>), Error> {
    let n = match d.tree().at(at) {
        Some(n) if n.type_name() == "location" => n,
        _ => return Err(Error::Payload(format!("{at} isn't a location"))),
    };
    Ok((n.id(), hexes_of(&n)))
}

/// `hexes` with `(q, r)` toggled: taken out when it is there, else appended. `None` when that
/// would leave the location on no hex.
fn toggled(mut hexes: Vec<(i64, i64)>, q: i64, r: i64) -> Option<(Vec<(i64, i64)>, bool)> {
    match hexes.iter().position(|&h| h == (q, r)) {
        Some(_) if hexes.len() == 1 => None,
        Some(i) => {
            hexes.remove(i);
            Some((hexes, false))
        }
        None => {
            hexes.push((q, r));
            Some((hexes, true))
        }
    }
}

/// A location on hex `(q, r)`, appended to the layer's `locations`: one edit.
fn add(
    tx: &mut Edit<'_>,
    layer: NodeId,
    q: i64,
    r: i64,
    name: Option<String>,
) -> rhizome_core::Result<NodeId> {
    let name = name
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| next_name(tx, layer, LOCATION_BASE));
    let node = tx.add_unique(layer, "location", "location")?;
    tx.set_value(node, "name", Value::Text(name))?;
    tx.set_value(node, "hexes", Value::Shaped(json!([{ "q": q, "r": r }])))?;
    tx.append_to_order(layer, LOCATIONS, node)?;
    Ok(node)
}

pub fn declare(c: &mut Commands<MapAndTerritory>) {
    c.add(
        "location.set-icon",
        |_| "Set Icon".into(),
        |d: &Doc, p: &serde_json::Value| {
            payload::<IconArgs>(p).is_ok_and(|a| location(d, &a.at).is_ok())
        },
        |d: &mut Doc, p: &serde_json::Value| set_icon(d, payload(p)?),
    );
    c.add(
        "locations.add",
        |_| "Add Location".into(),
        |d: &Doc, p: &serde_json::Value| {
            payload::<AddArgs>(p).is_ok_and(|a| locations_id(d, &a.at).is_ok())
        },
        |d: &mut Doc, p: &serde_json::Value| {
            let a: AddArgs = payload(p)?;
            let layer = locations_id(d, &a.at)?;
            Ok(Outcome::from(
                d.edit("Add Location", |tx| add(tx, layer, a.q, a.r, a.name))?
                    .1,
            ))
        },
    );
    c.add(
        "locations.hex",
        |_| "Grow or Shrink Location".into(),
        |d: &Doc, p: &serde_json::Value| {
            payload::<HexArgs>(p).is_ok_and(|a| {
                location(d, &a.at).is_ok_and(|(_, hexes)| toggled(hexes, a.q, a.r).is_some())
            })
        },
        |d: &mut Doc, p: &serde_json::Value| {
            let a: HexArgs = payload(p)?;
            let (id, hexes) = location(d, &a.at)?;
            let (next, grew) = toggled(hexes, a.q, a.r)
                .ok_or_else(|| Error::Payload("a location keeps at least one hex".into()))?;
            let label = if grew {
                "Grow Location"
            } else {
                "Shrink Location"
            };
            Ok(Outcome::from(
                d.edit(label, |tx| tx.set_value(id, "hexes", hexes_value(&next)))?
                    .1,
            ))
        },
    );
    c.add(
        "locations.move",
        |_| "Move Location".into(),
        |d: &Doc, p: &serde_json::Value| {
            payload::<MoveArgs>(p)
                .is_ok_and(|a| (a.dq, a.dr) != (0, 0) && location(d, &a.at).is_ok())
        },
        |d: &mut Doc, p: &serde_json::Value| {
            let a: MoveArgs = payload(p)?;
            if (a.dq, a.dr) == (0, 0) {
                return Err(Error::Payload("a move goes somewhere".into()));
            }
            let (id, hexes) = location(d, &a.at)?;
            let moved: Vec<(i64, i64)> = hexes.iter().map(|&(q, r)| (q + a.dq, r + a.dr)).collect();
            Ok(Outcome::from(
                d.edit("Move Location", |tx| {
                    tx.set_value(id, "hexes", hexes_value(&moved))
                })?
                .1,
            ))
        },
    );
}
