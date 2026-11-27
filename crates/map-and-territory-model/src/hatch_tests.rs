//! The hatch kind: `hatch.add`, its source reference and the style table, through commands by id.

use rhizome_core::{IdSource, Value};
use rhizome_pom::{Document, MemoryStore};
use serde_json::{json, Value as Json};

use super::hatch::{base_style, style_for, styles, Pattern};
use super::kinds::BASE_TYPES;
use super::palette::{catalogue, PaletteState};
use super::MapAndTerritory;

type Doc = Document<MapAndTerritory>;

const MAP: &str = "/maps/map";

fn run(d: &mut Doc, id: &str, p: Json) -> rhizome_pom::Result<rhizome_pom::Outcome> {
    d.run(id, &p)
}

fn add(d: &mut Doc, t: &str) -> String {
    run(d, "node.add", json!({ "parent": MAP, "type": t })).unwrap();
    format!("{MAP}/{t}")
}

/// A map with a hex noise layer, a freeform layer (`/maps/map/freeform`) and nothing else.
fn doc() -> Doc {
    let mut d = Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap();
    run(
        &mut d,
        "node.add",
        json!({ "parent": "/maps", "type": "map" }),
    )
    .unwrap();
    add(&mut d, "hex-noise");
    add(&mut d, "freeform");
    d
}

fn layer_types(d: &Doc) -> Vec<String> {
    d.tree()
        .at(MAP)
        .unwrap()
        .order("layers")
        .iter()
        .map(|n| n.type_name().to_string())
        .collect()
}

fn enabled(d: &Doc, at: &str) -> bool {
    d.commands(&json!({ "at": at }))
        .into_iter()
        .find(|(id, _, _)| id == "hatch.add")
        .unwrap()
        .2
}

#[test]
fn add_puts_hatch_above_freeform_with_source() {
    let mut d = doc();
    let before = layer_types(&d);
    run(&mut d, "hatch.add", json!({ "at": "/maps/map/freeform" })).unwrap();
    assert_eq!(
        layer_types(&d),
        ["paper", "hex-noise", "freeform", "hatch", "hexgrid"]
    );
    let hatch = d.tree().at("/maps/map/hatch").unwrap();
    assert_eq!(hatch.value("name"), Some(Value::Text("Hatch 01".into())));
    assert_eq!(
        hatch.resolve("source").unwrap().path().to_string(),
        "/maps/map/freeform"
    );
    assert_eq!(d.tree().undo_label(), Some("Add Hatch Layer"));
    d.undo().unwrap();
    assert!(d.tree().at("/maps/map/hatch").is_none());
    assert_eq!(layer_types(&d), before);
}

#[test]
fn add_lands_just_above_a_freeform_that_has_layers_over_it() {
    let mut d = doc();
    add(&mut d, "outline");
    run(&mut d, "hatch.add", json!({ "at": "/maps/map/freeform" })).unwrap();
    assert_eq!(
        layer_types(&d),
        [
            "paper",
            "hex-noise",
            "freeform",
            "hatch",
            "outline",
            "hexgrid"
        ]
    );
}

#[test]
fn add_refused_unless_freeform() {
    let mut d = doc();
    for at in [
        "/maps/map/hex-noise",
        "/maps/map/hexgrid",
        "/maps/map/nothing",
    ] {
        assert!(
            run(&mut d, "hatch.add", json!({ "at": at })).is_err(),
            "{at}"
        );
    }
    assert_eq!(layer_types(&d).len(), 4);
}

#[test]
fn enabled_tracks_selection() {
    let d = doc();
    assert!(enabled(&d, "/maps/map/freeform"));
    assert!(!enabled(&d, "/maps/map/hex-noise"));
    assert!(!enabled(&d, "/maps/map/hexgrid"));
    assert!(!enabled(&d, MAP));
    assert!(!enabled(&d, "/maps/map/nothing"));
    assert!(
        !d.commands(&json!({}))
            .into_iter()
            .find(|(id, _, _)| id == "hatch.add")
            .unwrap()
            .2
    );
}

#[test]
fn node_add_hatch_has_no_source() {
    let mut d = doc();
    run(
        &mut d,
        "node.add",
        json!({ "parent": MAP, "type": "hatch" }),
    )
    .unwrap();
    let hatch = d.tree().at("/maps/map/hatch").unwrap();
    assert!(hatch.resolve("source").is_none());
    assert_eq!(d.tree().undo_label(), Some("Add Hatch Layer"));
}

#[test]
fn delete_source_keeps_layer() {
    let mut d = doc();
    run(&mut d, "hatch.add", json!({ "at": "/maps/map/freeform" })).unwrap();
    run(&mut d, "edit.delete", json!({ "at": "/maps/map/freeform" })).unwrap();
    let hatch = d.tree().at("/maps/map/hatch").unwrap();
    assert!(hatch.resolve("source").is_none());
    assert_eq!(layer_types(&d), ["paper", "hex-noise", "hatch", "hexgrid"]);
}

#[test]
fn values_default_and_stay_in_range() {
    let mut d = doc();
    run(&mut d, "hatch.add", json!({ "at": "/maps/map/freeform" })).unwrap();
    let h = d.tree().at("/maps/map/hatch").unwrap();
    assert_eq!(h.value("inkShade"), Some(Value::Float(-0.2)));
    assert_eq!(h.value("density"), Some(Value::Float(1.0)));
    assert_eq!(h.value("variation"), Some(Value::Float(0.35)));
    let set = |d: &mut Doc, key: &str, v: f64| {
        run(
            d,
            "value.set",
            json!({ "at": "/maps/map/hatch", "key": key, "value": v }),
        )
    };
    assert!(set(&mut d, "density", 8.0).is_err());
    assert!(set(&mut d, "inkShade", 0.9).is_err());
    assert!(set(&mut d, "variation", 1.5).is_err());
    assert!(set(&mut d, "variation", -0.1).is_err());
    set(&mut d, "variation", 0.0).unwrap();
    set(&mut d, "variation", 1.0).unwrap();
    set(&mut d, "density", 2.0).unwrap();
}

#[test]
fn the_source_must_be_a_freeform_on_the_same_map() {
    let mut d = doc();
    run(&mut d, "hatch.add", json!({ "at": "/maps/map/freeform" })).unwrap();
    run(
        &mut d,
        "node.add",
        json!({ "parent": "/maps", "type": "map" }),
    )
    .unwrap();
    run(
        &mut d,
        "node.add",
        json!({ "parent": "/maps/map-2", "type": "freeform" }),
    )
    .unwrap();
    let other = d.tree().at("/maps/map-2/freeform").unwrap().id();
    let noise = d.tree().at("/maps/map/hex-noise").unwrap().id();
    let hatch = d.tree().at("/maps/map/hatch").unwrap().id();
    for target in [other, noise] {
        let result = d.edit("Point", |tx| {
            tx.set_ref(hatch, "source", rhizome_core::Ref::here(target))
        });
        assert!(result.is_err());
    }
}

/// Probe (story 3a): does a copy of a map remap the here-references inside it?
#[test]
fn duplicate_map_keeps_source_inside_copy() {
    let mut d = doc();
    run(&mut d, "hatch.add", json!({ "at": "/maps/map/freeform" })).unwrap();
    run(&mut d, "edit.duplicate", json!({ "at": MAP })).unwrap();
    let copy = d.tree().at("/maps/map-2").unwrap();
    let hatch = copy
        .children()
        .find(|c| c.type_name() == "hatch")
        .expect("the copy has its hatch layer");
    let source = hatch.resolve("source").expect("the copy's source resolves");
    assert_eq!(source.parent().unwrap().id(), copy.id());
    // and the original still points at its own
    let original = d.tree().at("/maps/map/hatch").unwrap();
    assert_eq!(
        original.resolve("source").unwrap().path().to_string(),
        "/maps/map/freeform"
    );
}

#[test]
fn duplicating_the_hatch_layer_alone_keeps_its_source() {
    let mut d = doc();
    run(&mut d, "hatch.add", json!({ "at": "/maps/map/freeform" })).unwrap();
    run(&mut d, "edit.duplicate", json!({ "at": "/maps/map/hatch" })).unwrap();
    let copy = d.tree().at("/maps/map/hatch-2").unwrap();
    assert_eq!(
        copy.resolve("source").unwrap().path().to_string(),
        "/maps/map/freeform"
    );
}

fn all_palettes() -> Vec<(&'static str, PaletteState)> {
    catalogue()
}

#[test]
fn style_table_covers_every_terrain() {
    let mut d = doc();
    for (name, p) in all_palettes() {
        run(&mut d, "palette.use", json!({ "at": MAP, "preset": name })).unwrap();
        let id = d.tree().at(MAP).unwrap().resolve("palette").unwrap().id();
        let table = &styles(d.tree())[&id.to_string()];
        for t in &p.terrains {
            assert!(table.contains_key(&t.id), "{name}: {}", t.id);
        }
        for b in BASE_TYPES {
            assert!(table.contains_key(*b), "{name}: {b}");
        }
    }
}

#[test]
fn a_map_with_no_palette_node_hatches_by_base_type() {
    let d = doc();
    let table = &styles(d.tree())[""];
    for b in BASE_TYPES {
        assert_eq!(table[*b], base_style(b), "{b}");
    }
}

#[test]
fn same_base_different_angle() {
    // two ids of one base type that hash to different offsets
    let angles: Vec<f64> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|id| style_for(id, "hills").angle)
        .collect();
    assert!(angles.windows(2).any(|w| w[0] != w[1]));
    for a in angles {
        assert!((30.0..=60.0).contains(&a), "{a}");
    }
}

#[test]
fn style_is_deterministic() {
    assert_eq!(
        style_for("bone-fields", "plains"),
        style_for("bone-fields", "plains")
    );
    // pinned: FNV-1a of this id, so a change of hash shows up here
    assert_eq!(
        style_for("bone-fields", "hills").angle,
        45.0 + ((fnv("bone-fields") % 7) as f64 - 3.0) * 5.0
    );
    assert_eq!(fnv("a"), 0xaf63_dc4c_8601_ec8c);
}

fn fnv(s: &str) -> u64 {
    super::hatch::fnv1a64(s)
}

#[test]
fn stipple_varies_its_seed_not_its_angle() {
    let seeds: Vec<u64> = ["a", "b", "c", "d", "e", "f", "g"]
        .iter()
        .map(|id| style_for(id, "forest").seed)
        .collect();
    assert!(seeds.iter().any(|s| *s != 21));
    assert!(seeds.iter().all(|s| (21..28).contains(s)));
    assert_eq!(style_for("a", "forest").angle, 0.0);
}

#[test]
fn base_type_keys_have_zero_offset() {
    let d = doc();
    let table = styles(d.tree());
    let one = table.values().next().expect("a palette");
    for b in BASE_TYPES {
        assert_eq!(one[*b], base_style(b), "{b}");
    }
    assert_eq!(base_style("water").pattern, Pattern::Lines);
    assert_eq!(base_style("mountains").layers, 2);
}

#[test]
fn derived_hatch_json_shape() {
    let d = doc();
    let mirrored = serde_json::to_value(super::Derived::of(d.tree())).unwrap();
    let (_, palette) = mirrored["hatch"]
        .as_object()
        .unwrap()
        .iter()
        .next()
        .unwrap();
    assert_eq!(
        palette["water"],
        json!({
            "pattern": "lines", "layers": 1, "angle": 0.0, "spacing": 0.17, "weight": 1.0,
            "pen": 0.7, "crossSize": 1.0, "crossAspect": 1.0, "jitter": 0.35, "seed": 31,
            "tone": 0.22
        })
    );
    assert_eq!(palette["mountains"]["pattern"], "crosses");
}

// ---- the brush: hatch.exclude and hatch.include (epic 35 story 6) ----

const HATCH: &str = "/maps/map/hatch";

/// The doc with a hatch layer over the freeform layer, which has three hexes painted.
fn hatched() -> Doc {
    let mut d = doc();
    run(&mut d, "hatch.add", json!({ "at": "/maps/map/freeform" })).unwrap();
    paint(&mut d, &[(0, 0), (1, 0), (20, 3)]);
    d
}

fn paint(d: &mut Doc, hexes: &[(i64, i64)]) {
    let cells: Vec<Json> = hexes
        .iter()
        .map(|&(q, r)| json!({ "q": q, "r": r, "terrainId": "forest" }))
        .collect();
    run(
        d,
        "freeform.paint",
        json!({ "at": "/maps/map/freeform", "cells": cells }),
    )
    .unwrap();
}

fn hexes(hs: &[(i64, i64)]) -> Json {
    json!(hs
        .iter()
        .map(|&(q, r)| json!({ "q": q, "r": r, "terrainId": "forest" }))
        .collect::<Vec<_>>())
}

fn excluded(d: &Doc) -> Vec<(i64, i64)> {
    match d.tree().at(HATCH).unwrap().value("excluded") {
        Some(Value::Shaped(v)) => v
            .as_array()
            .unwrap()
            .iter()
            .map(|h| (h["q"].as_i64().unwrap(), h["r"].as_i64().unwrap()))
            .collect(),
        other => panic!("excluded isn't a list: {other:?}"),
    }
}

fn command_enabled(d: &Doc, at: &str, id: &str) -> bool {
    d.commands(&json!({ "at": at, "hexes": [] }))
        .into_iter()
        .find(|(c, _, _)| c == id)
        .unwrap()
        .2
}

#[test]
fn a_new_hatch_layer_excludes_nothing() {
    let d = hatched();
    assert!(excluded(&d).is_empty());
}

#[test]
fn exclude_takes_hexes_out_and_include_puts_them_back() {
    let mut d = hatched();
    run(
        &mut d,
        "hatch.exclude",
        json!({ "at": HATCH, "hexes": hexes(&[(1, 0), (-2, 5), (0, 0)]) }),
    )
    .unwrap();
    assert_eq!(d.tree().undo_label(), Some("Erase Hatch"));
    assert_eq!(excluded(&d), [(-2, 5), (0, 0), (1, 0)], "sorted, canonical");
    run(
        &mut d,
        "hatch.include",
        json!({ "at": HATCH, "hexes": hexes(&[(0, 0)]) }),
    )
    .unwrap();
    assert_eq!(d.tree().undo_label(), Some("Paint Hatch"));
    assert_eq!(excluded(&d), [(-2, 5), (1, 0)]);
}

#[test]
fn each_command_is_one_undo_step() {
    let mut d = hatched();
    run(
        &mut d,
        "hatch.exclude",
        json!({ "at": HATCH, "hexes": hexes(&[(0, 0), (1, 0), (20, 3)]) }),
    )
    .unwrap();
    run(
        &mut d,
        "hatch.include",
        json!({ "at": HATCH, "hexes": hexes(&[(1, 0)]) }),
    )
    .unwrap();
    d.undo().unwrap();
    assert_eq!(excluded(&d), [(0, 0), (1, 0), (20, 3)]);
    d.undo().unwrap();
    assert!(excluded(&d).is_empty());
    d.redo().unwrap();
    assert_eq!(excluded(&d).len(), 3);
}

#[test]
fn a_change_that_moves_nothing_is_no_step() {
    let mut d = hatched();
    let undo = d.tree().undo_label().map(String::from);
    let r = run(
        &mut d,
        "hatch.include",
        json!({ "at": HATCH, "hexes": hexes(&[(0, 0), (9, 9)]) }),
    )
    .unwrap();
    assert!(matches!(r, rhizome_pom::Outcome::Nothing));
    run(
        &mut d,
        "hatch.exclude",
        json!({ "at": HATCH, "hexes": hexes(&[(0, 0)]) }),
    )
    .unwrap();
    let undo2 = d.tree().undo_label().map(String::from);
    let r = run(
        &mut d,
        "hatch.exclude",
        json!({ "at": HATCH, "hexes": hexes(&[(0, 0)]) }),
    )
    .unwrap();
    assert!(matches!(r, rhizome_pom::Outcome::Nothing));
    assert_eq!(d.tree().undo_label().map(String::from), undo2);
    assert_ne!(undo, undo2);
}

#[test]
fn an_unpainted_hex_can_be_excluded_and_stays_out_when_painted_later() {
    let mut d = hatched();
    run(
        &mut d,
        "hatch.exclude",
        json!({ "at": HATCH, "hexes": hexes(&[(7, 7)]) }),
    )
    .unwrap();
    assert_eq!(excluded(&d), [(7, 7)]);
    paint(&mut d, &[(7, 7)]);
    assert_eq!(excluded(&d), [(7, 7)]);
}

#[test]
fn an_excluded_hex_survives_the_source_being_repainted_and_erased() {
    let mut d = hatched();
    run(
        &mut d,
        "hatch.exclude",
        json!({ "at": HATCH, "hexes": hexes(&[(0, 0)]) }),
    )
    .unwrap();
    paint(&mut d, &[(0, 0), (1, 0)]);
    run(
        &mut d,
        "freeform.erase",
        json!({ "at": "/maps/map/freeform", "cells": [[0, 0]] }),
    )
    .unwrap();
    paint(&mut d, &[(0, 0)]);
    assert_eq!(excluded(&d), [(0, 0)]);
}

#[test]
fn only_a_hatch_layer_takes_the_brush() {
    let mut d = hatched();
    assert!(command_enabled(&d, HATCH, "hatch.exclude"));
    assert!(command_enabled(&d, HATCH, "hatch.include"));
    for at in [
        "/maps/map/freeform",
        "/maps/map/hex-noise",
        "/maps/map",
        "/nowhere",
    ] {
        assert!(!command_enabled(&d, at, "hatch.exclude"), "{at}");
        assert!(!command_enabled(&d, at, "hatch.include"), "{at}");
        assert!(run(
            &mut d,
            "hatch.exclude",
            json!({ "at": at, "hexes": hexes(&[(0, 0)]) })
        )
        .is_err());
    }
    assert!(
        run(&mut d, "hatch.exclude", json!({ "at": HATCH })).is_err(),
        "hexes are required"
    );
}

#[test]
fn the_excluded_hexes_round_trip_through_save_and_open() {
    let store = MemoryStore::default();
    let mut d = Document::new_with_ids(store.clone(), IdSource::sequential()).unwrap();
    run(
        &mut d,
        "node.add",
        json!({ "parent": "/maps", "type": "map" }),
    )
    .unwrap();
    add(&mut d, "freeform");
    run(&mut d, "hatch.add", json!({ "at": "/maps/map/freeform" })).unwrap();
    run(
        &mut d,
        "hatch.exclude",
        json!({ "at": HATCH, "hexes": hexes(&[(3, -4), (0, 0)]) }),
    )
    .unwrap();
    d.save_as("/hatch.campaign").unwrap();
    let (d2, _report) = Document::<MapAndTerritory>::open(store, "/hatch.campaign").unwrap();
    assert_eq!(excluded(&d2), [(0, 0), (3, -4)]);
    assert_eq!(
        d2.tree()
            .at(HATCH)
            .unwrap()
            .resolve("source")
            .unwrap()
            .type_name(),
        "freeform"
    );
}
