//! `locations.add` and the location kind's policy, through commands by id.

use rhizome_core::{IdSource, Value};
use rhizome_pom::{Document, MemoryStore};
use serde_json::json;

use super::locations::{key, KeyEntry, LOCATIONS};
use super::{coords, MapAndTerritory};

type Doc = Document<MapAndTerritory>;

const MAP: &str = "/maps/map";
const LAYER: &str = "/maps/map/locations";

fn doc() -> Doc {
    let mut d = Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap();
    d.run("node.add", &json!({ "parent": "/maps", "type": "map" }))
        .unwrap();
    d.run("node.add", &json!({ "parent": MAP, "type": "locations" }))
        .unwrap();
    d
}

fn names(d: &Doc) -> Vec<String> {
    d.tree()
        .at(LAYER)
        .unwrap()
        .order(LOCATIONS)
        .iter()
        .map(|n| match n.value("name") {
            Some(Value::Text(t)) => t,
            other => panic!("name is {other:?}"),
        })
        .collect()
}

#[test]
fn a_locations_layer_goes_below_the_grid() {
    let d = doc();
    let kinds: Vec<String> = d
        .tree()
        .at(MAP)
        .unwrap()
        .order("layers")
        .iter()
        .map(|n| n.type_name().to_string())
        .collect();
    assert_eq!(kinds, ["paper", "locations", "hexgrid"]);
}

#[test]
fn add_puts_a_named_location_on_a_hex_in_one_undo_step() {
    let mut d = doc();
    d.run(
        "locations.add",
        &json!({ "at": LAYER, "q": 2, "r": -1, "name": "Reedwall Keep" }),
    )
    .unwrap();
    assert_eq!(d.tree().undo_label(), Some("Add Location"));
    d.run("locations.add", &json!({ "at": LAYER, "q": 0, "r": 0 }))
        .unwrap();
    d.run("locations.add", &json!({ "at": LAYER, "q": 1, "r": 0 }))
        .unwrap();
    assert_eq!(names(&d), ["Reedwall Keep", "Location 01", "Location 02"]);
    let keep = &d.tree().at(LAYER).unwrap().order(LOCATIONS)[0];
    assert_eq!(
        keep.value("hexes"),
        Some(Value::Shaped(json!([{ "q": 2, "r": -1 }])))
    );
    d.undo().unwrap();
    assert_eq!(names(&d), ["Reedwall Keep", "Location 01"]);
}

#[test]
fn deleting_a_location_takes_it_out_of_the_order() {
    let mut d = doc();
    d.run("locations.add", &json!({ "at": LAYER, "q": 0, "r": 0 }))
        .unwrap();
    d.run("locations.add", &json!({ "at": LAYER, "q": 1, "r": 0 }))
        .unwrap();
    let first = d.tree().at(LAYER).unwrap().order(LOCATIONS)[0]
        .path()
        .to_string();
    d.run("edit.delete", &json!({ "at": first })).unwrap();
    assert_eq!(names(&d), ["Location 02"]);
}

#[test]
fn a_location_lives_only_in_a_locations_layer() {
    let mut d = doc();
    assert!(d
        .run("locations.add", &json!({ "at": MAP, "q": 0, "r": 0 }))
        .is_err());
    assert!(d
        .run("node.add", &json!({ "parent": MAP, "type": "location" }))
        .is_err());
    assert!(!d
        .is_enabled(
            "locations.add",
            &json!({ "at": "/maps/map/hexgrid", "q": 0, "r": 0 })
        )
        .unwrap());
}

#[test]
fn hidden_and_the_words_are_plain_values() {
    let mut d = doc();
    d.run(
        "locations.add",
        &json!({ "at": LAYER, "q": 0, "r": 0, "name": "Sunken Chapel" }),
    )
    .unwrap();
    let at = d.tree().at(LAYER).unwrap().order(LOCATIONS)[0]
        .path()
        .to_string();
    for (key, v) in [
        ("hidden", json!(true)),
        ("note", json!("under the mere")),
        ("description", json!("The bell still rings at low water.")),
        ("category", json!("shrine")),
    ] {
        d.run("value.set", &json!({ "at": at, "key": key, "value": v }))
            .unwrap();
    }
    assert!(d
        .run(
            "value.set",
            &json!({ "at": at, "key": "category", "value": "castle" })
        )
        .is_err());
}

fn hexes(d: &Doc, at: &str) -> serde_json::Value {
    match d.tree().at(at).unwrap().value("hexes") {
        Some(Value::Shaped(v)) => v,
        other => panic!("hexes is {other:?}"),
    }
}

#[test]
fn a_location_grows_into_an_area_and_shrinks_back() {
    let mut d = doc();
    d.run(
        "locations.add",
        &json!({ "at": LAYER, "q": 0, "r": 0, "name": "The Mire" }),
    )
    .unwrap();
    let at = d.tree().at(LAYER).unwrap().order(LOCATIONS)[0]
        .path()
        .to_string();
    d.run("locations.hex", &json!({ "at": at, "q": 1, "r": 0 }))
        .unwrap();
    assert_eq!(d.tree().undo_label(), Some("Grow Location"));
    d.run("locations.hex", &json!({ "at": at, "q": 1, "r": -1 }))
        .unwrap();
    assert_eq!(
        hexes(&d, &at),
        json!([{ "q": 0, "r": 0 }, { "q": 1, "r": 0 }, { "q": 1, "r": -1 }])
    );
    d.run("locations.hex", &json!({ "at": at, "q": 0, "r": 0 }))
        .unwrap();
    assert_eq!(d.tree().undo_label(), Some("Shrink Location"));
    assert_eq!(
        hexes(&d, &at),
        json!([{ "q": 1, "r": 0 }, { "q": 1, "r": -1 }])
    );
    d.undo().unwrap();
    assert_eq!(hexes(&d, &at)[0], json!({ "q": 0, "r": 0 }));
}

#[test]
fn a_location_keeps_its_last_hex() {
    let mut d = doc();
    d.run("locations.add", &json!({ "at": LAYER, "q": 2, "r": 3 }))
        .unwrap();
    let at = d.tree().at(LAYER).unwrap().order(LOCATIONS)[0]
        .path()
        .to_string();
    let last = json!({ "at": at, "q": 2, "r": 3 });
    assert!(!d.is_enabled("locations.hex", &last).unwrap());
    assert!(d.run("locations.hex", &last).is_err());
    assert!(!d
        .is_enabled("locations.hex", &json!({ "at": LAYER, "q": 0, "r": 0 }))
        .unwrap());
    assert_eq!(hexes(&d, &at), json!([{ "q": 2, "r": 3 }]));
}

fn place(d: &mut Doc, layer: &str, name: &str, values: &[(&str, serde_json::Value)]) {
    d.run(
        "locations.add",
        &json!({ "at": layer, "q": 0, "r": 0, "name": name }),
    )
    .unwrap();
    let at = d
        .tree()
        .at(layer)
        .unwrap()
        .order(LOCATIONS)
        .last()
        .unwrap()
        .path()
        .to_string();
    for (k, v) in values {
        d.run("value.set", &json!({ "at": at, "key": k, "value": v }))
            .unwrap();
    }
}

#[test]
fn the_key_numbers_from_the_top_layer_and_lists_the_unnumbered_last() {
    let mut d = doc();
    // a second and a third layer, each added above the first
    d.run("node.add", &json!({ "parent": MAP, "type": "locations" }))
        .unwrap();
    d.run("node.add", &json!({ "parent": MAP, "type": "locations" }))
        .unwrap();
    let layers: Vec<String> = d
        .tree()
        .at(MAP)
        .unwrap()
        .order("layers")
        .iter()
        .filter(|n| n.type_name() == "locations")
        .map(|n| n.path().to_string())
        .collect();
    let [low, mid, top] = &layers[..] else {
        panic!("{layers:?}")
    };
    place(
        &mut d,
        low,
        "Reedwall Keep",
        &[("description", json!("Held by the Vane."))],
    );
    place(
        &mut d,
        low,
        "Sunken Chapel",
        &[("hidden", json!(true)), ("category", json!("shrine"))],
    );
    place(&mut d, top, "Gallows Ford", &[]);
    place(&mut d, mid, "Old Road", &[]);
    d.run(
        "value.set",
        &json!({ "at": mid, "key": "numbered", "value": false }),
    )
    .unwrap();

    let k = key(&d, MAP).unwrap();
    let rows: Vec<(Option<u32>, &str)> = k
        .entries
        .iter()
        .map(|e| (e.number, e.name.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            (Some(1), "Gallows Ford"),
            (Some(2), "Reedwall Keep"),
            (Some(3), "Sunken Chapel"),
            (None, "Old Road"),
        ]
    );
    assert_eq!(
        k.entries[2],
        KeyEntry {
            number: Some(3),
            name: "Sunken Chapel".into(),
            category: "Shrine".into(),
            at: None,
            description: String::new(),
            icon: None,
            hidden: true,
        }
    );
    assert_eq!(k.entries[1].description, "Held by the Vane.");
    assert!(key(&d, LAYER).is_none());

    // a layer switched off keeps its numbers but hides its places from a print
    d.run(
        "value.set",
        &json!({ "at": top, "key": "visible", "value": false }),
    )
    .unwrap();
    let k = key(&d, MAP).unwrap();
    assert_eq!((k.entries[0].number, k.entries[0].hidden), (Some(1), true));
    assert!(!k.entries[1].hidden);

    // so does a place switched off by itself, as one undo step
    let keep = d.tree().at(low.as_str()).unwrap().order("locations")[0]
        .path()
        .to_string();
    d.run("node.set-visible", &json!({ "at": keep, "visible": false }))
        .unwrap();
    assert_eq!(d.tree().undo_label(), Some("Hide Place"));
    let entry = key(&d, MAP).unwrap().entries[1].clone();
    assert_eq!((entry.number, entry.hidden), (Some(2), true));
    d.undo().unwrap();
    assert!(!key(&d, MAP).unwrap().entries[1].hidden);
}

#[test]
fn move_shifts_an_area_whole_in_one_undo_step() {
    let mut d = doc();
    d.run(
        "locations.add",
        &json!({ "at": LAYER, "q": 0, "r": 0, "name": "The Mire" }),
    )
    .unwrap();
    let at = d.tree().at(LAYER).unwrap().order(LOCATIONS)[0]
        .path()
        .to_string();
    d.run("locations.hex", &json!({ "at": at, "q": 1, "r": -1 }))
        .unwrap();
    assert!(!d
        .is_enabled("locations.move", &json!({ "at": at, "dq": 0, "dr": 0 }))
        .unwrap());
    d.run("locations.move", &json!({ "at": at, "dq": 2, "dr": 1 }))
        .unwrap();
    assert_eq!(d.tree().undo_label(), Some("Move Location"));
    assert_eq!(
        hexes(&d, &at),
        json!([{ "q": 2, "r": 1 }, { "q": 3, "r": 0 }])
    );
    assert!(d
        .run("locations.move", &json!({ "at": LAYER, "dq": 1, "dr": 0 }))
        .is_err());
}

#[test]
fn a_location_keeps_one_hex_at_least_and_each_once() {
    let mut d = doc();
    d.run("locations.add", &json!({ "at": LAYER, "q": 0, "r": 0 }))
        .unwrap();
    let at = d.tree().at(LAYER).unwrap().order(LOCATIONS)[0]
        .path()
        .to_string();
    let set = |d: &mut Doc, v: serde_json::Value| {
        d.run(
            "value.set",
            &json!({ "at": at, "key": "hexes", "value": v }),
        )
    };
    assert!(set(&mut d, json!([])).is_err());
    assert!(set(&mut d, json!([{ "q": 1, "r": 1 }, { "q": 1, "r": 1 }])).is_err());
    set(&mut d, json!([{ "q": 1, "r": 1 }])).unwrap();
}

fn set(d: &mut Doc, at: &str, key: &str, value: serde_json::Value) {
    d.run(
        "value.set",
        &json!({ "at": at, "key": key, "value": value }),
    )
    .unwrap();
}

/// A place on `hexes` of the layer at `layer`.
fn on(d: &mut Doc, layer: &str, name: &str, hexes: &[(i64, i64)]) {
    let (q, r) = hexes[0];
    d.run(
        "locations.add",
        &json!({ "at": layer, "q": q, "r": r, "name": name }),
    )
    .unwrap();
    let at = d.tree().at(layer).unwrap().order(LOCATIONS);
    let at = at.last().unwrap().path().to_string();
    for &(q, r) in &hexes[1..] {
        d.run("locations.hex", &json!({ "at": at, "q": q, "r": r }))
            .unwrap();
    }
}

fn at_of(d: &Doc) -> Vec<Option<String>> {
    key(d, MAP)
        .unwrap()
        .entries
        .into_iter()
        .map(|e| e.at)
        .collect()
}

const GRID: &str = "/maps/map/hexgrid";

#[test]
fn a_place_is_at_its_hexs_name_and_an_area_at_its_first_in_reading_order() {
    let mut d = doc();
    set(&mut d, GRID, "coordinates", json!("cells"));
    on(&mut d, LAYER, "Keep", &[(3, 2)]);
    // on a pointy grid (2, -1) is higher up; on a flat one (-1, 0) is
    on(&mut d, LAYER, "Mire", &[(2, -1), (-1, 0)]);
    // the higher hex is off the paper, so the key names the next
    on(&mut d, LAYER, "Edge", &[(0, -100), (0, 1)]);
    on(&mut d, LAYER, "Nowhere", &[(200, 200)]);
    for (orientation, mire) in [("pointy", (2, -1)), ("flat", (-1, 0))] {
        for rows in ["top", "bottom"] {
            set(&mut d, GRID, "orientation", json!(orientation));
            set(&mut d, GRID, "rowsFrom", json!(rows));
            let grid = coords::Grid::of(&d.tree().at(MAP).unwrap());
            let name = |(q, r)| coords::name(q, r, &grid);
            assert!(name((3, 2)).is_some());
            assert_eq!(
                at_of(&d),
                [name((3, 2)), name(mire), name((0, 1)), None],
                "{orientation} {rows}"
            );
        }
    }
}

#[test]
fn the_key_names_a_places_hex_wherever_the_names_are_printed() {
    let mut d = doc();
    on(&mut d, LAYER, "Keep", &[(3, 2)]);
    set(&mut d, GRID, "coordinates", json!("cells"));
    let cells = at_of(&d);
    assert!(cells[0].is_some());
    for coordinates in ["edges", "both"] {
        set(&mut d, GRID, "coordinates", json!(coordinates));
        assert_eq!(at_of(&d), cells, "{coordinates}");
    }
    set(&mut d, GRID, "coordinates", json!("none"));
    assert_eq!(at_of(&d), [None]);
}

#[test]
fn unnumbered_places_are_listed_by_where_they_are_only_on_a_map_that_prints_names() {
    let mut d = doc();
    d.run("node.add", &json!({ "parent": MAP, "type": "locations" }))
        .unwrap();
    let layers = d.tree().at(MAP).unwrap().order("layers");
    let other = layers[layers.len() - 2].path().to_string();
    set(&mut d, LAYER, "numbered", json!(false));
    on(&mut d, LAYER, "South", &[(0, 3)]);
    on(&mut d, LAYER, "North east", &[(5, -3)]);
    on(&mut d, LAYER, "North west", &[(-2, -3)]);
    on(&mut d, &other, "Second", &[(4, 4)]);
    on(&mut d, &other, "First in number", &[(-4, -4)]);
    let listed = |d: &Doc| -> Vec<String> {
        key(d, MAP)
            .unwrap()
            .entries
            .into_iter()
            .map(|e| e.name)
            .collect()
    };
    let stored = [
        "Second",
        "First in number",
        "South",
        "North east",
        "North west",
    ];
    for coordinates in [None, Some("none")] {
        if let Some(c) = coordinates {
            set(&mut d, GRID, "coordinates", json!(c));
        }
        assert_eq!(listed(&d), stored);
        assert!(at_of(&d).iter().all(Option::is_none));
    }
    set(&mut d, GRID, "coordinates", json!("cells"));
    for rows in ["top", "bottom"] {
        set(&mut d, GRID, "rowsFrom", json!(rows));
        assert_eq!(
            listed(&d),
            [
                "Second",
                "First in number",
                "North west",
                "North east",
                "South"
            ]
        );
    }
}

#[test]
fn an_unlisted_layer_takes_no_key_entry_and_no_number() {
    let mut d = doc();
    // above the first layer, so it would number first
    d.run("node.add", &json!({ "parent": MAP, "type": "locations" }))
        .unwrap();
    let furniture = d
        .tree()
        .at(MAP)
        .unwrap()
        .order("layers")
        .iter()
        .rev()
        .find(|n| n.type_name() == "locations")
        .unwrap()
        .path()
        .to_string();
    on(&mut d, LAYER, "The lamp", &[(0, 0)]);
    on(&mut d, &furniture, "Bed", &[(1, 0)]);
    let entries = |d: &Doc| -> Vec<(Option<u32>, String)> {
        let key = key(d, MAP).unwrap();
        key.entries
            .into_iter()
            .map(|e| (e.number, e.name))
            .collect()
    };
    assert_eq!(
        entries(&d),
        [(Some(1), "Bed".into()), (Some(2), "The lamp".into())]
    );

    set(&mut d, &furniture, "listed", json!(false));
    assert_eq!(entries(&d), [(Some(1), "The lamp".into())]);
    let numbers = crate::Derived::of(d.tree()).numbers;
    assert_eq!(numbers.values().copied().collect::<Vec<_>>(), [1]);

    // unnumbered as well changes nothing: still out of the key
    set(&mut d, &furniture, "numbered", json!(false));
    assert_eq!(entries(&d), [(Some(1), "The lamp".into())]);
}
