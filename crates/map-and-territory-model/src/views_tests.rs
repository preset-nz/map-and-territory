//! Map views (epic 37 story 1): what a view draws, and what it may do to its base.

use rhizome_core::{IdSource, Ref, Value};
use rhizome_pom::{Document, MemoryStore, ObjectModel};
use serde_json::{json, Value as Json};

use super::coords;
use super::derived::Derived;
use super::locations::key;
use super::views;
use super::MapAndTerritory;

type Doc = Document<MapAndTerritory>;

const BASE: &str = "/maps/map";
const VIEW: &str = "/maps/map-2";

fn run(d: &mut Doc, id: &str, payload: Json) {
    d.run(id, &payload).unwrap();
}

fn refused(d: &mut Doc, id: &str, payload: Json) -> String {
    d.run(id, &payload).unwrap_err().to_string()
}

fn set(d: &mut Doc, at: &str, key: &str, value: Json) {
    run(
        d,
        "value.set",
        json!({ "at": at, "key": key, "value": value }),
    );
}

fn add(d: &mut Doc, map: &str, kind: &str, name: &str) {
    run(
        d,
        "node.add",
        json!({ "parent": map, "type": kind, "name": name }),
    );
}

fn add_above(d: &mut Doc, map: &str, name: &str, above: &str) {
    run(
        d,
        "node.add",
        json!({ "parent": map, "type": "freeform", "name": name, "above": above }),
    );
}

/// The layers `map` draws, bottom first, by name; the anchors by their kind.
fn drawn(d: &Doc, map: &str) -> Vec<String> {
    let map = d.tree().at(map).unwrap();
    views::stack(&map)
        .iter()
        .map(|n| match (n.type_name(), n.value("name")) {
            ("paper" | "hexgrid", _) => n.type_name().to_string(),
            (_, Some(Value::Text(name))) => name,
            other => panic!("{other:?}"),
        })
        .collect()
}

fn id(d: &Doc, at: &str) -> String {
    d.tree().at(at).unwrap().id().to_string()
}

fn path_of(d: &Doc, map: &str, name: &str) -> String {
    let map = d.tree().at(map).unwrap();
    views::stack(&map)
        .iter()
        .find(|n| n.value("name") == Some(Value::Text(name.into())))
        .unwrap()
        .path()
        .to_string()
}

/// A base with two freeform layers, "low" under "high", and a view of it.
fn doc() -> Doc {
    let mut d = Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap();
    run(
        &mut d,
        "node.add",
        json!({ "parent": "/maps", "type": "map", "name": "Stretch" }),
    );
    add(&mut d, BASE, "freeform", "low");
    add(&mut d, BASE, "freeform", "high");
    run(&mut d, "map.add-view", json!({ "at": BASE }));
    d
}

#[test]
fn an_own_layer_stays_on_its_anchor_when_the_base_adds_and_reorders() {
    let mut d = doc();
    let low = path_of(&d, BASE, "low");
    add_above(&mut d, VIEW, "sea", &low);
    assert_eq!(drawn(&d, VIEW), ["paper", "low", "sea", "high", "hexgrid"]);

    add_above(&mut d, BASE, "new", &low);
    assert_eq!(
        drawn(&d, VIEW),
        ["paper", "low", "sea", "new", "high", "hexgrid"]
    );
    run(&mut d, "edit.move-to-front", json!({ "at": low }));
    assert_eq!(
        drawn(&d, VIEW),
        ["paper", "new", "high", "low", "sea", "hexgrid"]
    );
}

#[test]
fn an_own_layer_drops_below_the_grid_when_its_anchor_goes() {
    let mut d = doc();
    let low = path_of(&d, BASE, "low");
    add_above(&mut d, VIEW, "sea", &low);
    run(&mut d, "edit.delete", json!({ "at": low }));
    assert_eq!(drawn(&d, VIEW), ["paper", "high", "sea", "hexgrid"]);
}

#[test]
fn layers_added_to_a_view_land_where_they_were_asked_to() {
    let mut d = doc();
    let low = path_of(&d, BASE, "low");
    add(&mut d, VIEW, "freeform", "cloud");
    add_above(&mut d, VIEW, "sea", &low);
    let sea = path_of(&d, VIEW, "sea");
    add_above(&mut d, VIEW, "foam", &sea);
    // straight above the base layer, so under what is already on it
    add_above(&mut d, VIEW, "sand", &low);
    add(&mut d, VIEW, "freeform", "birds");
    assert_eq!(
        drawn(&d, VIEW),
        ["paper", "low", "sand", "sea", "foam", "high", "cloud", "birds", "hexgrid"]
    );
    assert_eq!(drawn(&d, BASE), ["paper", "low", "high", "hexgrid"]);
}

#[test]
fn a_new_layer_in_a_view_is_numbered_past_the_bases() {
    let mut d = doc();
    run(
        &mut d,
        "node.add",
        json!({ "parent": BASE, "type": "freeform" }),
    );
    run(
        &mut d,
        "node.add",
        json!({ "parent": VIEW, "type": "freeform" }),
    );
    assert_eq!(drawn(&d, VIEW)[3..5], ["Freeform 01", "Freeform 02"]);
}

/// Runs a move on `name` and returns what the view draws.
fn moved(d: &mut Doc, id: &str, name: &str) -> Vec<String> {
    let at = path_of(d, VIEW, name);
    run(d, id, json!({ "at": at }));
    drawn(d, VIEW)
}

#[test]
fn a_views_layer_moves_one_step_in_what_is_drawn_across_the_bases() {
    let mut d = doc();
    add(&mut d, VIEW, "freeform", "a");
    add(&mut d, VIEW, "freeform", "b");
    let start = ["paper", "low", "high", "a", "b", "hexgrid"];
    assert_eq!(drawn(&d, VIEW), start);

    let down = "edit.move-later";
    let up = "edit.move-earlier";
    assert_eq!(
        moved(&mut d, down, "b"),
        ["paper", "low", "high", "b", "a", "hexgrid"]
    );
    assert_eq!(
        moved(&mut d, down, "b"),
        ["paper", "low", "b", "high", "a", "hexgrid"]
    );
    assert_eq!(
        moved(&mut d, down, "a"),
        ["paper", "low", "b", "a", "high", "hexgrid"]
    );
    assert_eq!(
        moved(&mut d, down, "a"),
        ["paper", "low", "a", "b", "high", "hexgrid"]
    );
    assert_eq!(
        moved(&mut d, up, "a"),
        ["paper", "low", "b", "a", "high", "hexgrid"]
    );
    assert_eq!(
        moved(&mut d, up, "a"),
        ["paper", "low", "b", "high", "a", "hexgrid"]
    );
    assert_eq!(
        moved(&mut d, down, "b"),
        ["paper", "b", "low", "high", "a", "hexgrid"]
    );
    assert_eq!(drawn(&d, BASE), ["paper", "low", "high", "hexgrid"]);

    // never under the paper nor over the grid
    for (id, name) in [(down, "b"), (up, "a")] {
        let at = path_of(&d, VIEW, name);
        refused(&mut d, id, json!({ "at": at }));
    }
}

#[test]
fn a_move_to_an_end_is_one_undo_step_and_the_top_holds_when_the_base_grows() {
    let mut d = doc();
    add(&mut d, VIEW, "freeform", "a");
    let back = moved(&mut d, "edit.move-to-back", "a");
    assert_eq!(back, ["paper", "a", "low", "high", "hexgrid"]);
    d.undo().unwrap();
    assert_eq!(drawn(&d, VIEW), ["paper", "low", "high", "a", "hexgrid"]);
    d.redo().unwrap();
    assert_eq!(drawn(&d, VIEW), back);

    moved(&mut d, "edit.move-to-front", "a");
    add(&mut d, BASE, "freeform", "newer");
    assert_eq!(
        drawn(&d, VIEW),
        ["paper", "low", "high", "newer", "a", "hexgrid"]
    );
}

#[test]
fn a_move_counts_only_what_is_drawn() {
    let mut d = doc();
    add(&mut d, VIEW, "freeform", "a");
    let high = id(&d, &path_of(&d, BASE, "high"));
    run(
        &mut d,
        "map.set-hidden",
        json!({ "at": VIEW, "layer": high, "hidden": true }),
    );
    assert_eq!(
        moved(&mut d, "edit.move-later", "a"),
        ["paper", "a", "low", "hexgrid"]
    );
}

#[test]
fn a_layer_can_be_added_above_one_the_view_hides() {
    let mut d = doc();
    let low = path_of(&d, BASE, "low");
    let hidden = id(&d, &low);
    run(
        &mut d,
        "map.set-hidden",
        json!({ "at": VIEW, "layer": hidden, "hidden": true }),
    );
    add_above(&mut d, VIEW, "a", &low);
    assert_eq!(drawn(&d, VIEW), ["paper", "a", "high", "hexgrid"]);
}

#[test]
fn a_views_list_keeps_what_it_hides_in_place_but_not_what_its_base_hides() {
    let mut d = doc();
    let (low, high) = (path_of(&d, BASE, "low"), path_of(&d, BASE, "high"));
    let (low, high) = (id(&d, &low), id(&d, &high));
    run(
        &mut d,
        "map.set-hidden",
        json!({ "at": VIEW, "layer": low, "hidden": true }),
    );
    run(&mut d, "map.add-view", json!({ "at": VIEW }));
    let further = "/maps/map-3";
    run(
        &mut d,
        "map.set-hidden",
        json!({ "at": further, "layer": high, "hidden": true }),
    );
    let derived = Derived::of(d.tree());
    let view = id(&d, VIEW);
    assert_eq!(derived.listed[&view].len(), derived.stacks[&view].len() + 1);
    assert_eq!(derived.listed[&view][1], low);
    let further = id(&d, further);
    assert!(!derived.listed[&further].contains(&low));
    assert_eq!(derived.listed[&further][1], high);
    assert!(!derived.stacks[&further].contains(&high));
}

#[test]
fn a_base_cycle_is_refused() {
    let mut d = doc();
    run(&mut d, "map.add-view", json!({ "at": VIEW }));
    for to in ["/maps/map-3", VIEW] {
        let to = d.tree().at(to).unwrap().id();
        let why = d
            .edit("raw", |tx| tx.set_ref(VIEW, views::BASE, Ref::here(to)))
            .unwrap_err()
            .to_string();
        assert!(why.contains("view of itself"), "{why}");
    }
}

#[test]
fn a_base_cannot_be_changed_into_an_invalid_map() {
    let mut d = doc();
    let (base, view) = (
        d.tree().at(BASE).unwrap().id(),
        d.tree().at(VIEW).unwrap().id(),
    );
    // a plain map has a paper and grid, so it can't become a view
    let r = d.edit("raw", |tx| tx.set_ref(BASE, views::BASE, Ref::here(view)));
    assert!(r.is_err());
    // and a view has neither, so it can't stop being one
    assert!(d.edit("raw", |tx| tx.clear_ref(VIEW, views::BASE)).is_err());
    // nor be left with its base gone
    assert!(d.edit("raw", |tx| tx.remove(base)).is_err());
}

#[test]
fn a_view_of_a_view_draws_the_whole_chain() {
    let mut d = doc();
    let low = path_of(&d, BASE, "low");
    add_above(&mut d, VIEW, "sea", &low);
    run(&mut d, "map.add-view", json!({ "at": VIEW }));
    let further = "/maps/map-3";
    let sea = path_of(&d, VIEW, "sea");
    add_above(&mut d, further, "foam", &sea);
    add(&mut d, further, "freeform", "cloud");
    assert_eq!(
        drawn(&d, further),
        ["paper", "low", "sea", "foam", "high", "cloud", "hexgrid"]
    );
    // what the middle view hides is gone below it, and its anchor still holds
    run(
        &mut d,
        "map.set-hidden",
        json!({ "at": VIEW, "layer": low, "hidden": true }),
    );
    assert_eq!(drawn(&d, VIEW), ["paper", "sea", "high", "hexgrid"]);
    assert_eq!(
        drawn(&d, further),
        ["paper", "sea", "foam", "high", "cloud", "hexgrid"]
    );
}

#[test]
fn a_hidden_layer_leaves_the_stack_and_the_base_is_untouched() {
    let mut d = doc();
    let low = path_of(&d, BASE, "low");
    add_above(&mut d, VIEW, "sea", &low);
    let layer = id(&d, &low);
    run(
        &mut d,
        "map.set-hidden",
        json!({ "at": VIEW, "layer": layer, "hidden": true }),
    );
    assert_eq!(drawn(&d, VIEW), ["paper", "sea", "high", "hexgrid"]);
    assert_eq!(drawn(&d, BASE), ["paper", "low", "high", "hexgrid"]);
    assert_eq!(d.tree().undo_label(), Some("Hide Layer"));
    run(
        &mut d,
        "map.set-hidden",
        json!({ "at": VIEW, "layer": layer, "hidden": false }),
    );
    assert_eq!(drawn(&d, VIEW), ["paper", "low", "sea", "high", "hexgrid"]);
}

#[test]
fn a_view_cannot_hide_the_paper_the_grid_or_what_is_not_in_its_base() {
    let mut d = doc();
    add(&mut d, VIEW, "freeform", "cloud");
    for layer in [
        format!("{BASE}/paper"),
        format!("{BASE}/hexgrid"),
        path_of(&d, VIEW, "cloud"),
    ] {
        refused(
            &mut d,
            "map.set-hidden",
            json!({ "at": VIEW, "layer": layer, "hidden": true }),
        );
    }
    let low = path_of(&d, BASE, "low");
    refused(
        &mut d,
        "map.set-hidden",
        json!({ "at": BASE, "layer": low, "hidden": true }),
    );
}

#[test]
fn a_view_has_its_bases_paper_and_grid() {
    let mut d = doc();
    set(&mut d, &format!("{BASE}/paper"), "aspect", json!("4:3"));
    set(&mut d, &format!("{BASE}/hexgrid"), "size", json!(40.0));
    set(
        &mut d,
        &format!("{BASE}/hexgrid"),
        "coordinates",
        json!("edges"),
    );
    set(
        &mut d,
        &format!("{BASE}/hexgrid"),
        "coordinateEvery",
        json!(2),
    );
    let derived = Derived::of(d.tree());
    let (base, view) = (id(&d, BASE), id(&d, VIEW));
    assert_eq!(derived.papers[&view], derived.papers[&base]);
    assert_eq!(derived.coordinates[&view], derived.coordinates[&base]);
    // and so its border
    assert_eq!(derived.coordinates[&view].border.columns[1].text, "C");
    assert!(coords::printed(&d.tree().at(VIEW).unwrap()));
    assert_eq!(derived.inks[&view], derived.inks[&base]);
    assert_eq!(derived.stacks.keys().collect::<Vec<_>>(), [&view]);
}

/// Adds a locations layer called `name` with `count` places called after it.
fn add_places(d: &mut Doc, map: &str, name: &str, count: i32) {
    add(d, map, "locations", name);
    let at = path_of(d, map, name);
    for q in 0..count {
        let place = format!("{name} {q}");
        run(
            d,
            "locations.add",
            json!({ "at": at, "q": q, "r": 0, "name": place }),
        );
    }
}

/// The key of `map`: each entry's number and name.
fn numbered(d: &Doc, map: &str) -> Vec<(u32, String)> {
    key(d, map)
        .unwrap()
        .entries
        .into_iter()
        .map(|e| (e.number.unwrap(), e.name))
        .collect()
}

fn entries(of: &[(u32, &str)]) -> Vec<(u32, String)> {
    of.iter().map(|(n, name)| (*n, name.to_string())).collect()
}

#[test]
fn a_views_own_places_number_on_from_the_bases() {
    let mut d = doc();
    add_places(&mut d, BASE, "keep", 2);
    add_places(&mut d, VIEW, "boat", 1);
    assert_eq!(numbered(&d, BASE), entries(&[(1, "keep 0"), (2, "keep 1")]));
    assert_eq!(
        numbered(&d, VIEW),
        entries(&[(1, "keep 0"), (2, "keep 1"), (3, "boat 0")])
    );
    let mut all: Vec<_> = Derived::of(d.tree()).numbers.into_values().collect();
    all.sort();
    assert_eq!(all, [1, 2, 3]);
}

#[test]
fn a_hidden_base_layer_leaves_a_gap_in_the_numbers() {
    let mut d = doc();
    add_places(&mut d, BASE, "keep", 1);
    add_places(&mut d, BASE, "well", 1);
    add_places(&mut d, VIEW, "boat", 1);
    let well = path_of(&d, BASE, "well");
    run(
        &mut d,
        "map.set-hidden",
        json!({ "at": VIEW, "layer": well, "hidden": true }),
    );
    // "well" is on top, so it holds number 1
    assert_eq!(numbered(&d, VIEW), entries(&[(2, "keep 0"), (3, "boat 0")]));
}

#[test]
fn a_view_of_a_view_numbers_on_from_its_base() {
    let mut d = doc();
    run(&mut d, "map.add-view", json!({ "at": VIEW }));
    let further = "/maps/map-3";
    add_places(&mut d, BASE, "keep", 1);
    add_places(&mut d, VIEW, "boat", 1);
    add_places(&mut d, further, "gull", 1);
    assert_eq!(numbered(&d, VIEW), entries(&[(1, "keep 0"), (2, "boat 0")]));
    assert_eq!(
        numbered(&d, further),
        entries(&[(1, "keep 0"), (2, "boat 0"), (3, "gull 0")])
    );
}

#[test]
fn a_view_follows_its_bases_setting_until_given_one() {
    let mut d = doc();
    let drawn_with = |d: &Doc| {
        let map = d.tree().at(VIEW).unwrap();
        super::palette::palette_of(d.tree(), &map)
            .unwrap()
            .path()
            .to_string()
    };
    let campaigns = drawn_with(&d);
    run(
        &mut d,
        "palette.use",
        json!({ "at": BASE, "preset": "Space Opera" }),
    );
    let bases = drawn_with(&d);
    assert_ne!(bases, campaigns);
    run(
        &mut d,
        "palette.use",
        json!({ "at": VIEW, "preset": "Street Level" }),
    );
    assert_ne!(drawn_with(&d), bases);
    run(&mut d, "palette.use", json!({ "at": VIEW }));
    assert_eq!(drawn_with(&d), bases);
}

#[test]
fn a_map_with_views_is_not_deleted_and_the_refusal_names_them() {
    let mut d = doc();
    run(&mut d, "map.add-view", json!({ "at": BASE }));
    let why = refused(&mut d, "edit.delete", json!({ "at": BASE }));
    assert!(why.contains("Stretch, view; Stretch, view 02"), "{why}");
    for view in [VIEW, "/maps/map-3"] {
        run(&mut d, "edit.delete", json!({ "at": view }));
    }
    run(&mut d, "edit.delete", json!({ "at": BASE }));
}

#[test]
fn a_new_view_is_one_undo_step_with_its_own_copy_of_the_furniture() {
    let mut d = Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap();
    for name in ["Stretch", "Other"] {
        run(
            &mut d,
            "node.add",
            json!({ "parent": "/maps", "type": "map", "name": name }),
        );
    }
    for kind in ["title", "compass"] {
        run(&mut d, "node.add", json!({ "parent": BASE, "type": kind }));
    }
    set(&mut d, BASE, "hand", json!("drawn"));
    set(&mut d, BASE, "layout", json!("map-full"));
    run(&mut d, "map.add-view", json!({ "at": BASE }));

    let maps = d.tree().at("/maps").unwrap().order("maps");
    let view = maps[1];
    assert_eq!(
        view.value("name"),
        Some(Value::Text("Stretch, view".into()))
    );
    assert_eq!(view.value("hand"), Some(Value::Choice("drawn".into())));
    assert_eq!(view.value("layout"), Some(Value::Choice("map-full".into())));
    assert_eq!(view.reference("palette"), None);
    let furniture: Vec<_> = view
        .order("furniture")
        .iter()
        .map(|n| n.type_name().to_string())
        .collect();
    assert_eq!(furniture, ["title", "compass"]);
    assert_eq!(view.children().count(), 2);

    let title = format!("{}/title", maps_path(&d, 1));
    set(&mut d, &title, "subtitle", json!("high"));
    let base_title = d.tree().at(format!("{BASE}/title").as_str()).unwrap();
    assert_eq!(
        base_title.value("subtitle"),
        Some(Value::Text(String::new()))
    );

    d.undo().unwrap();
    assert_eq!(d.tree().undo_label(), Some("New View of Map"));
    d.undo().unwrap();
    assert_eq!(d.tree().at("/maps").unwrap().children().count(), 2);
    assert_eq!(d.tree().at("/maps").unwrap().order("maps").len(), 2);
}

fn maps_path(d: &Doc, i: usize) -> String {
    d.tree().at("/maps").unwrap().order("maps")[i]
        .path()
        .to_string()
}

#[test]
fn a_duplicated_view_keeps_its_base_and_a_duplicated_base_has_no_views() {
    let mut d = doc();
    let low = path_of(&d, BASE, "low");
    add_above(&mut d, VIEW, "sea", &low);
    let high = id(&d, &path_of(&d, BASE, "high"));
    run(
        &mut d,
        "map.set-hidden",
        json!({ "at": VIEW, "layer": high, "hidden": true }),
    );

    run(&mut d, "edit.duplicate", json!({ "at": VIEW }));
    let copy = maps_path(&d, 2);
    assert_eq!(drawn(&d, &copy), drawn(&d, VIEW));

    run(&mut d, "edit.duplicate", json!({ "at": BASE }));
    let base = maps_path(&d, 1);
    run(&mut d, "edit.delete", json!({ "at": base }));

    // a layer duplicated in the view stays on the same base layer
    let sea = path_of(&d, VIEW, "sea");
    run(&mut d, "edit.duplicate", json!({ "at": sea }));
    assert_eq!(drawn(&d, VIEW), ["paper", "low", "sea", "sea", "hexgrid"]);
}

#[test]
fn a_pasted_view_keeps_its_base_and_one_pasted_without_it_is_refused() {
    let mut d = doc();
    let fragment = d.tree().extract([VIEW]).unwrap().to_text();
    run(
        &mut d,
        "edit.paste",
        json!({ "parent": "/maps", "fragment": fragment }),
    );
    let pasted = d.tree().at("/maps").unwrap().children().count();
    assert_eq!(pasted, 3);
    let mut other =
        Document::<MapAndTerritory>::new_with_ids(MemoryStore::default(), IdSource::Ulid).unwrap();
    refused(
        &mut other,
        "edit.paste",
        json!({ "parent": "/maps", "fragment": fragment }),
    );
}

#[test]
fn a_view_is_saved_and_reopened() {
    let store = MemoryStore::default();
    let mut d = Document::new_with_ids(store.clone(), IdSource::sequential()).unwrap();
    run(
        &mut d,
        "node.add",
        json!({ "parent": "/maps", "type": "map" }),
    );
    add(&mut d, BASE, "freeform", "low");
    add(&mut d, BASE, "freeform", "high");
    run(&mut d, "map.add-view", json!({ "at": BASE }));
    let low = path_of(&d, BASE, "low");
    add_above(&mut d, VIEW, "sea", &low);
    let high = id(&d, &path_of(&d, BASE, "high"));
    run(
        &mut d,
        "map.set-hidden",
        json!({ "at": VIEW, "layer": high, "hidden": true }),
    );
    moved(&mut d, "edit.move-later", "sea");
    d.save_as("/views.campaign").unwrap();

    let (open, report) = Document::<MapAndTerritory>::open(store, "/views.campaign").unwrap();
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    assert_eq!(drawn(&open, VIEW), ["paper", "sea", "low", "hexgrid"]);
}

#[test]
fn a_plain_document_derives_nothing_new() {
    let mut d = doc();
    add(&mut d, BASE, "locations", "places");
    let places = path_of(&d, BASE, "places");
    run(
        &mut d,
        "locations.add",
        json!({ "at": places, "q": 0, "r": 0 }),
    );
    run(&mut d, "edit.delete", json!({ "at": VIEW }));
    let json = serde_json::to_value(MapAndTerritory::mirrored(&Derived::of(d.tree()))).unwrap();
    assert!(json.get("stacks").is_none());
    assert!(json.get("listed").is_none());
    assert_eq!(json["numbers"].as_object().unwrap().len(), 1);
    let map = d.tree().at(BASE).unwrap();
    assert!(views::stack(&map)
        .iter()
        .map(|n| n.id())
        .eq(map.order("layers").iter().map(|n| n.id())));
}
