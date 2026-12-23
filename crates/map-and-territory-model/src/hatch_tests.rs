//! The hatch kind: `hatch.add`, its source reference and the style table, through commands by id.

use rhizome_core::{IdSource, Value};
use rhizome_pom::{Document, MemoryStore};
use serde_json::{json, Value as Json};

use super::hatch::{base_style, shading_style, style_for, styles, Pattern, SHADING};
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
fn add_refused_unless_freeform_or_noise() {
    let mut d = doc();
    for at in ["/maps/map/hexgrid", "/maps/map/nothing"] {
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
    assert!(enabled(&d, "/maps/map/hex-noise"), "either mode");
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
    assert_eq!(h.value("ink"), Some(Value::Choice("hex".into())));
    assert_eq!(h.value("inkShade"), Some(Value::Float(-0.2)));
    assert_eq!(h.value("density"), Some(Value::Float(1.0)));
    assert_eq!(h.value("variation"), Some(Value::Float(0.5)));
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
    let result = d.edit("Point", |tx| {
        tx.set_ref(hatch, "source", rhizome_core::Ref::here(other))
    });
    assert!(result.is_err());
    // a hex noise layer on the same map is a source the check accepts, in either mode
    d.edit("Point", |tx| {
        tx.set_ref(hatch, "source", rhizome_core::Ref::here(noise))
    })
    .unwrap();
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
        .map(|&(q, r)| json!({ "q": q, "r": r, "terrainId": "ash-thickets" }))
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
        .map(|&(q, r)| json!({ "q": q, "r": r, "terrainId": "ash-thickets" }))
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

// ---- disconnect (epic 35 story 7) ----

const FREEFORM: &str = "/maps/map/freeform";

/// A chunk's stored voxels under a layer, by name; None when the layer has no such chunk.
fn chunk_voxels(d: &Doc, layer: &str, name: &str) -> Option<Json> {
    match d.tree().at(layer)?.child(name)?.value("voxels") {
        Some(Value::Shaped(v)) => Some(v),
        other => panic!("chunk {name} has no voxels: {other:?}"),
    }
}

fn chunk_names(d: &Doc, layer: &str) -> Vec<String> {
    d.tree()
        .at(layer)
        .unwrap()
        .order("chunks")
        .iter()
        .map(|c| c.name().to_string())
        .collect()
}

fn source_names(d: &Doc) -> Vec<String> {
    chunk_names(d, FREEFORM)
}

fn disconnect(d: &mut Doc) -> rhizome_pom::Result<rhizome_pom::Outcome> {
    run(d, "hatch.disconnect", json!({ "at": HATCH }))
}

fn linked(d: &Doc) -> bool {
    d.tree().at(HATCH).unwrap().resolve("source").is_some()
}

/// The hatched doc, with a colour override and a hex in a far chunk, so the copy has to carry
/// terrain and colour over more than one block.
fn painted() -> Doc {
    let mut d = hatched();
    run(
        &mut d,
        "freeform.paint",
        json!({ "at": FREEFORM, "cells": [
            { "q": 2, "r": 2, "terrainId": "blood-mires", "color": [0.1, 0.2, 0.3, 1.0] },
            { "q": -5, "r": -17, "terrainId": "iron-graves" },
        ]}),
    )
    .unwrap();
    d
}

#[test]
fn disconnect_copies_the_sources_chunks_cell_for_cell() {
    let mut d = painted();
    assert!(chunk_names(&d, HATCH).is_empty(), "empty while linked");
    disconnect(&mut d).unwrap();
    assert!(!linked(&d));
    let names = source_names(&d);
    assert!(names.len() >= 3);
    assert_eq!(chunk_names(&d, HATCH), names, "same chunks, same order");
    for n in &names {
        assert_eq!(
            chunk_voxels(&d, HATCH, n),
            chunk_voxels(&d, FREEFORM, n),
            "chunk {n}"
        );
    }
    // the copy is the layer's own: new nodes, not the source's
    let own = d.tree().at(HATCH).unwrap().child("0_0").unwrap().id();
    let theirs = d.tree().at(FREEFORM).unwrap().child("0_0").unwrap().id();
    assert_ne!(own, theirs);
}

#[test]
fn the_source_changing_afterwards_changes_nothing_on_the_hatch_layer() {
    let mut d = painted();
    disconnect(&mut d).unwrap();
    let names = chunk_names(&d, HATCH);
    let snapshot: Vec<_> = names.iter().map(|n| chunk_voxels(&d, HATCH, n)).collect();
    let all = || json!({ "at": FREEFORM, "cells": [[0, 0], [1, 0], [20, 3], [2, 2], [-5, -17]] });
    run(&mut d, "freeform.erase", all()).unwrap();
    paint(&mut d, &[(7, 7), (40, 40)]);
    run(
        &mut d,
        "node.set-visible",
        json!({ "at": FREEFORM, "visible": false }),
    )
    .unwrap();
    assert_eq!(chunk_names(&d, HATCH), names);
    let after: Vec<_> = names.iter().map(|n| chunk_voxels(&d, HATCH, n)).collect();
    assert_eq!(after, snapshot);
    // and deleting the old source leaves the layer and its chunks
    run(&mut d, "edit.delete", json!({ "at": FREEFORM })).unwrap();
    assert!(d.tree().at(HATCH).is_some());
    let after: Vec<_> = names.iter().map(|n| chunk_voxels(&d, HATCH, n)).collect();
    assert_eq!(after, snapshot);
}

#[test]
fn disconnect_is_one_undo_step_that_restores_the_link() {
    let mut d = painted();
    let source = d.tree().at(HATCH).unwrap().resolve("source").unwrap().id();
    disconnect(&mut d).unwrap();
    assert_eq!(d.tree().undo_label(), Some("Disconnect Hatch Layer"));
    d.undo().unwrap();
    assert!(linked(&d));
    assert_eq!(
        d.tree().at(HATCH).unwrap().resolve("source").unwrap().id(),
        source
    );
    assert!(chunk_names(&d, HATCH).is_empty());
    assert!(d.tree().at(HATCH).unwrap().children().next().is_none());
    // the step before it is the paint, so exactly one step was undone
    assert_eq!(d.tree().undo_label(), Some("Paint"));
    d.redo().unwrap();
    assert!(!linked(&d));
    assert_eq!(chunk_names(&d, HATCH), source_names(&d));
}

#[test]
fn disconnect_keeps_the_hexes_taken_out() {
    let mut d = painted();
    run(
        &mut d,
        "hatch.exclude",
        json!({ "at": HATCH, "hexes": hexes(&[(1, 0)]) }),
    )
    .unwrap();
    disconnect(&mut d).unwrap();
    assert_eq!(excluded(&d), [(1, 0)]);
    // the brush still works on the disconnected layer
    run(
        &mut d,
        "hatch.exclude",
        json!({ "at": HATCH, "hexes": hexes(&[(0, 0)]) }),
    )
    .unwrap();
    run(
        &mut d,
        "hatch.include",
        json!({ "at": HATCH, "hexes": hexes(&[(1, 0)]) }),
    )
    .unwrap();
    assert_eq!(excluded(&d), [(0, 0)]);
}

#[test]
fn disconnect_needs_a_linked_hatch_layer() {
    let mut d = painted();
    let id = "hatch.disconnect";
    assert!(command_enabled(&d, HATCH, id));
    assert!(!command_enabled(&d, FREEFORM, id), "a freeform layer");
    assert!(
        !command_enabled(&d, "/maps/map/hex-noise", id),
        "a hex noise layer"
    );
    assert!(!command_enabled(&d, "/maps/map", id), "a map");
    assert!(disconnect_at(&mut d, FREEFORM).is_err());
    disconnect(&mut d).unwrap();
    assert!(!command_enabled(&d, HATCH, id), "already disconnected");
    assert!(disconnect(&mut d).is_err());
    // a hatch layer made with no source is unlinked too
    run(
        &mut d,
        "node.add",
        json!({ "parent": MAP, "type": "hatch" }),
    )
    .unwrap();
    assert!(!command_enabled(&d, "/maps/map/hatch-2", id));
}

fn link(d: &mut Doc, at: &str, source: &str) -> rhizome_pom::Result<rhizome_pom::Outcome> {
    run(d, "hatch.link", json!({ "at": at, "source": source }))
}

fn link_enabled(d: &Doc, at: &str, source: &str) -> bool {
    d.commands(&json!({ "at": at, "source": source }))
        .into_iter()
        .find(|(c, _, _)| c == "hatch.link")
        .unwrap()
        .2
}

#[test]
fn link_points_a_disconnected_layer_at_a_source_and_drops_its_chunks() {
    let mut d = painted();
    run(
        &mut d,
        "hatch.exclude",
        json!({ "at": HATCH, "hexes": hexes(&[(1, 0)]) }),
    )
    .unwrap();
    disconnect(&mut d).unwrap();
    assert!(!chunk_names(&d, HATCH).is_empty());
    assert!(link_enabled(&d, HATCH, FREEFORM));
    link(&mut d, HATCH, FREEFORM).unwrap();
    assert!(linked(&d));
    let source = d.tree().at(FREEFORM).unwrap().id();
    assert_eq!(
        d.tree().at(HATCH).unwrap().resolve("source").unwrap().id(),
        source
    );
    assert!(chunk_names(&d, HATCH).is_empty());
    assert!(d.tree().at(HATCH).unwrap().children().next().is_none());
    assert_eq!(excluded(&d), [(1, 0)], "the hexes taken out are kept");
}

#[test]
fn link_is_one_undo_step() {
    let mut d = painted();
    disconnect(&mut d).unwrap();
    let names = chunk_names(&d, HATCH);
    link(&mut d, HATCH, FREEFORM).unwrap();
    assert_eq!(d.tree().undo_label(), Some("Set Hatch Source"));
    d.undo().unwrap();
    assert!(!linked(&d));
    assert_eq!(chunk_names(&d, HATCH), names);
    assert_eq!(d.tree().undo_label(), Some("Disconnect Hatch Layer"));
    d.redo().unwrap();
    assert!(linked(&d));
    assert!(chunk_names(&d, HATCH).is_empty());
}

#[test]
fn link_moves_a_linked_layer_to_another_freeform_layer() {
    let mut d = painted();
    add(&mut d, "freeform");
    let other = "/maps/map/freeform-2";
    link(&mut d, HATCH, other).unwrap();
    assert_eq!(
        d.tree().at(HATCH).unwrap().resolve("source").unwrap().id(),
        d.tree().at(other).unwrap().id()
    );
}

#[test]
fn linking_to_the_source_it_has_changes_nothing() {
    let mut d = painted();
    let label = d.tree().undo_label().map(str::to_string);
    link(&mut d, HATCH, FREEFORM).unwrap();
    assert_eq!(d.tree().undo_label().map(str::to_string), label);
    assert!(linked(&d));
}

#[test]
fn link_refuses_a_non_freeform_or_another_maps_layer() {
    let mut d = painted();
    disconnect(&mut d).unwrap();
    let noise = "/maps/map/hexgrid";
    assert!(link(&mut d, HATCH, noise).is_err());
    assert!(!link_enabled(&d, HATCH, noise));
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
    let foreign = "/maps/map-2/freeform";
    assert!(link(&mut d, HATCH, foreign).is_err());
    assert!(!link_enabled(&d, HATCH, foreign));
    assert!(
        link(&mut d, FREEFORM, FREEFORM).is_err(),
        "not a hatch layer"
    );
    assert!(link(&mut d, HATCH, "/maps/map/nothing").is_err());
    assert!(!linked(&d));
    assert!(
        !chunk_names(&d, HATCH).is_empty(),
        "a refusal changes nothing"
    );
}

fn disconnect_at(d: &mut Doc, at: &str) -> rhizome_pom::Result<rhizome_pom::Outcome> {
    run(d, "hatch.disconnect", json!({ "at": at }))
}

#[test]
fn a_source_that_was_deleted_cannot_be_disconnected() {
    let mut d = painted();
    run(&mut d, "edit.delete", json!({ "at": FREEFORM })).unwrap();
    assert!(!command_enabled(&d, HATCH, "hatch.disconnect"));
    assert!(chunk_names(&d, HATCH).is_empty());
}

#[test]
fn a_chunk_still_belongs_under_a_freeform_or_hatch_layer_only() {
    let mut d = painted();
    assert!(d
        .edit("x", |tx| tx.add(MAP, "chunk", "0_0").map(|_| ()))
        .is_err());
    assert!(d
        .edit("x", |tx| tx
            .add("/maps/map/hex-noise", "chunk", "0_0")
            .map(|_| ()))
        .is_err());
}

#[test]
fn a_disconnected_layer_round_trips_through_save_and_open() {
    let store = MemoryStore::default();
    let mut d = Document::new_with_ids(store.clone(), IdSource::sequential()).unwrap();
    run(
        &mut d,
        "node.add",
        json!({ "parent": "/maps", "type": "map" }),
    )
    .unwrap();
    add(&mut d, "freeform");
    run(&mut d, "hatch.add", json!({ "at": FREEFORM })).unwrap();
    paint(&mut d, &[(0, 0), (21, -3)]);
    disconnect(&mut d).unwrap();
    let names = chunk_names(&d, HATCH);
    let voxels: Vec<_> = names.iter().map(|n| chunk_voxels(&d, HATCH, n)).collect();
    d.save_as("/hatch.campaign").unwrap();
    let (d2, _report) = Document::<MapAndTerritory>::open(store, "/hatch.campaign").unwrap();
    assert!(!linked(&d2));
    assert_eq!(chunk_names(&d2, HATCH), names);
    let again: Vec<_> = names.iter().map(|n| chunk_voxels(&d2, HATCH, n)).collect();
    assert_eq!(again, voxels);
    assert!(!voxels.is_empty());
}

#[test]
fn duplicating_a_disconnected_layer_keeps_its_own_chunks() {
    let mut d = painted();
    disconnect(&mut d).unwrap();
    run(&mut d, "edit.duplicate", json!({ "at": HATCH })).unwrap();
    let copy = "/maps/map/hatch-2";
    assert_eq!(chunk_names(&d, copy), chunk_names(&d, HATCH));
    let ids: Vec<_> = d
        .tree()
        .at(copy)
        .unwrap()
        .children()
        .map(|c| c.id())
        .collect();
    for n in d.tree().at(copy).unwrap().order("chunks") {
        assert!(ids.contains(&n.id()));
    }
}

// ---- story 11b: a Hex Noise layer as the source ----

const NOISE: &str = "/maps/map/hex-noise";

fn set_value(d: &mut Doc, at: &str, key: &str, value: Json) {
    run(
        d,
        "value.set",
        json!({ "at": at, "key": key, "value": value }),
    )
    .unwrap();
}

/// The doc with the noise layer in paint mode and a hatch layer over it.
fn noise_hatched() -> Doc {
    let mut d = doc();
    set_value(&mut d, NOISE, "mode", json!("paint"));
    run(&mut d, "hatch.add", json!({ "at": NOISE })).unwrap();
    d
}

/// The hexes a layer's own chunks hold, with each one's terrain id.
fn held(d: &Doc, layer: &str) -> std::collections::BTreeMap<(i64, i64), String> {
    let mut out = std::collections::BTreeMap::new();
    for name in chunk_names(d, layer) {
        let (cq, cr) = name.split_once('_').unwrap();
        let (cq, cr): (i64, i64) = (cq.parse().unwrap(), cr.parse().unwrap());
        let grid = super::voxels::decode(&chunk_voxels(d, layer, &name).unwrap()).unwrap();
        for (slot, v) in grid.iter().enumerate() {
            if let Some(v) = v {
                let (q, r) = (cq * 16 + (slot as i64 % 16), cr * 16 + (slot as i64 / 16));
                out.insert((q, r), v["terrainId"].as_str().unwrap().to_string());
            }
        }
    }
    out
}

/// Each voxel of a layer's own chunks names its terrain's base type, as a painted one does.
fn every_voxel_has_a_base_type(d: &Doc, layer: &str) -> bool {
    chunk_names(d, layer).iter().all(|name| {
        let grid = super::voxels::decode(&chunk_voxels(d, layer, name).unwrap()).unwrap();
        grid.iter().flatten().all(|v| v["baseType"].is_string())
    })
}

fn covered(d: &Doc) -> (std::collections::BTreeSet<(i64, i64)>, String) {
    let id = d.tree().at(NOISE).unwrap().id().to_string();
    let n = &d.projection().noise[&id];
    let cells =
        n.q.iter()
            .zip(&n.r)
            .map(|(&q, &r)| (i64::from(q), i64::from(r)))
            .collect();
    (cells, n.terrain.clone())
}

#[test]
fn add_takes_a_noise_layer_in_either_mode() {
    let mut d = doc();
    assert!(enabled(&d, NOISE), "shape mode");
    run(&mut d, "hatch.add", json!({ "at": NOISE })).unwrap();
    d.undo().unwrap();
    assert_eq!(layer_types(&d).len(), 4);
    set_value(&mut d, NOISE, "mode", json!("paint"));
    assert!(enabled(&d, NOISE));
    run(&mut d, "hatch.add", json!({ "at": NOISE })).unwrap();
    assert_eq!(
        layer_types(&d),
        ["paper", "hex-noise", "hatch", "freeform", "hexgrid"]
    );
    let hatch = d.tree().at(HATCH).unwrap();
    assert_eq!(hatch.resolve("source").unwrap().path().to_string(), NOISE);
    assert_eq!(d.tree().undo_label(), Some("Add Hatch Layer"));
    d.undo().unwrap();
    assert!(d.tree().at(HATCH).is_none());
}

#[test]
fn link_takes_a_noise_layer_in_either_mode_and_drops_the_layers_own_chunks() {
    let mut d = painted();
    disconnect(&mut d).unwrap();
    assert!(!chunk_names(&d, HATCH).is_empty());
    assert!(link_enabled(&d, HATCH, NOISE), "shape mode");
    set_value(&mut d, NOISE, "mode", json!("paint"));
    assert!(link_enabled(&d, HATCH, NOISE));
    link(&mut d, HATCH, NOISE).unwrap();
    assert_eq!(
        d.tree()
            .at(HATCH)
            .unwrap()
            .resolve("source")
            .unwrap()
            .path()
            .to_string(),
        NOISE
    );
    assert!(chunk_names(&d, HATCH).is_empty());
    assert_eq!(d.tree().undo_label(), Some("Set Hatch Source"));
}

#[test]
fn disconnect_is_off_while_the_source_is_a_shape_mode_noise_layer() {
    let mut d = noise_hatched();
    assert!(command_enabled(&d, HATCH, "hatch.disconnect"));
    set_value(&mut d, NOISE, "mode", json!("shape"));
    assert!(linked(&d), "switching the mode keeps the link");
    assert!(!command_enabled(&d, HATCH, "hatch.disconnect"));
    assert!(disconnect(&mut d).is_err());
    assert!(linked(&d));
    set_value(&mut d, NOISE, "mode", json!("paint"));
    assert!(command_enabled(&d, HATCH, "hatch.disconnect"));
}

#[test]
fn the_shading_style_is_in_every_table_and_clashes_with_no_terrain() {
    let mut d = doc();
    for (name, p) in all_palettes() {
        run(&mut d, "palette.use", json!({ "at": MAP, "preset": name })).unwrap();
        let id = d.tree().at(MAP).unwrap().resolve("palette").unwrap().id();
        let table = &styles(d.tree())[&id.to_string()];
        assert_eq!(table[SHADING], shading_style(), "{name}");
        assert!(p.terrains.iter().all(|t| t.id != SHADING), "{name}");
    }
    assert!(styles(d.tree())[""].contains_key(SHADING));
    assert_eq!(shading_style().pattern, Pattern::Lines);
}

#[test]
fn a_shape_mode_noise_layer_carries_the_shading_key_and_each_hexes_tone_and_grey() {
    let mut d = noise_hatched();
    let id = d.tree().at(NOISE).unwrap().id().to_string();
    set_value(&mut d, NOISE, "mode", json!("shape"));
    set_value(&mut d, NOISE, "intensity", json!(0.5));
    let n = d.projection().noise[&id].clone();
    assert_eq!(n.terrain, SHADING);
    assert_eq!(n.tone.len(), n.v.len());
    assert_eq!(n.grey.len(), n.v.len());
    for i in 0..n.v.len() {
        let dark = f64::from(n.v[i]) * 0.5;
        assert!((f64::from(n.tone[i]) - (1.0 - dark)).abs() < 1e-6);
        assert_eq!(n.grey[i], (dark * 255.0).floor() as u8);
    }
    // a higher value is a lighter hex with less tone
    let (lo, hi) = (
        (0..n.v.len())
            .min_by(|&a, &b| n.v[a].total_cmp(&n.v[b]))
            .unwrap(),
        (0..n.v.len())
            .max_by(|&a, &b| n.v[a].total_cmp(&n.v[b]))
            .unwrap(),
    );
    assert!(n.tone[lo] > n.tone[hi] && n.grey[lo] < n.grey[hi]);
    // intensity moves them and the cells stay
    set_value(&mut d, NOISE, "intensity", json!(1.0));
    let m = &d.projection().noise[&id];
    assert_eq!((&m.q, &m.key), (&n.q, &n.key));
    assert_ne!(m.shade_key, n.shade_key);
    assert_ne!(m.tone, n.tone);
    // paint mode carries none of it
    set_value(&mut d, NOISE, "mode", json!("paint"));
    let p = &d.projection().noise[&id];
    assert!(p.tone.is_empty() && p.grey.is_empty() && p.shade_key.is_empty());
    assert_ne!(p.terrain, SHADING);
}

#[test]
fn disconnect_from_noise_copies_its_hexes_in_the_resolved_terrain() {
    let mut d = noise_hatched();
    let second = setting_terrains(&d)[1].clone();
    set_value(&mut d, NOISE, "terrain", json!(second));
    let (cells, terrain) = covered(&d);
    assert_eq!(terrain, second);
    assert!(cells.len() > 100);
    disconnect(&mut d).unwrap();
    assert!(!linked(&d));
    let copy = held(&d, HATCH);
    assert_eq!(
        copy.keys()
            .copied()
            .collect::<std::collections::BTreeSet<_>>(),
        cells
    );
    assert!(copy.values().all(|t| *t == second));
    assert!(every_voxel_has_a_base_type(&d, HATCH));
    assert_eq!(d.tree().undo_label(), Some("Disconnect Hatch Layer"));
    d.undo().unwrap();
    assert!(linked(&d));
    assert!(chunk_names(&d, HATCH).is_empty());
}

fn setting_terrains(d: &Doc) -> Vec<String> {
    let palette = d
        .tree()
        .at("/campaign/campaign")
        .unwrap()
        .resolve("palette")
        .unwrap();
    match palette.value("terrains") {
        Some(Value::Shaped(j)) => j
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["id"].as_str().unwrap().to_string())
            .collect(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_empty_terrain_disconnects_as_the_settings_first() {
    let mut d = noise_hatched();
    // the map follows the campaign's setting
    let first = setting_terrains(&d)[0].clone();
    assert_eq!(covered(&d).1, first);
    set_value(&mut d, NOISE, "terrain", json!("no-such-terrain"));
    assert_eq!(
        covered(&d).1,
        first,
        "an unknown terrain falls back to the first"
    );
    disconnect(&mut d).unwrap();
    assert!(held(&d, HATCH).values().all(|t| *t == first));
}

#[test]
fn the_noise_changing_after_disconnect_changes_nothing() {
    let mut d = noise_hatched();
    disconnect(&mut d).unwrap();
    let before = held(&d, HATCH);
    set_value(&mut d, NOISE, "seed", json!("another"));
    assert_eq!(held(&d, HATCH), before);
}
