//! Which terrain a painted hex is: the rule `terrain.rs` holds for Rust and the webview.

use rhizome_core::IdSource;
use rhizome_pom::{Document, MemoryStore};
use serde_json::json;

use super::terrain::{stands, Terrains};
use super::MapAndTerritory;

fn doc() -> Document<MapAndTerritory> {
    let mut d = Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap();
    d.run("node.add", &json!({ "parent": "/maps", "type": "map" }))
        .unwrap();
    d
}

#[test]
fn a_hex_is_its_id_then_its_base_type_then_an_old_base_id_then_plains() {
    let d = doc();
    let terrains = Terrains::of(d.tree(), &d.tree().at("/maps/map").unwrap());
    let first = |base| terrains.first_of(base).unwrap();
    let second_water = terrains
        .iter()
        .filter(|t| t.1 == "water")
        .nth(1)
        .map(|t| t.0.to_string());
    if let Some(id) = second_water {
        assert_eq!(terrains.resolve(&id, "plains"), Some(id.as_str()));
    }
    assert_eq!(terrains.resolve("gone", "water"), Some(first("water")));
    assert_eq!(terrains.resolve("water", ""), Some(first("water")));
    assert_eq!(terrains.resolve("gone", ""), Some(first("plains")));
    assert_eq!(terrains.resolve("", ""), Some(first("plains")));
}

#[test]
fn only_hexes_the_setting_lacks_are_listed() {
    let mut d = doc();
    d.run(
        "node.add",
        &json!({ "parent": "/maps/map", "type": "freeform" }),
    )
    .unwrap();
    let map = d.tree().at("/maps/map").unwrap();
    let terrains = Terrains::of(d.tree(), &map);
    let water = terrains.first_of("water").unwrap().to_string();
    let plains = terrains.first_of("plains").unwrap().to_string();
    let theme = super::palette::palette_of(d.tree(), &map)
        .unwrap()
        .id()
        .to_string();
    d.run(
        "freeform.paint",
        &json!({ "at": "/maps/map/freeform", "cells": [{ "q": 0, "r": 0, "terrainId": water }] }),
    )
    .unwrap();
    let table = stands(d.tree());
    // a painted id the setting has needs no entry
    assert_eq!(
        table[&theme],
        std::collections::BTreeMap::from([("|".to_string(), plains)])
    );
}

/// A map that changes setting keeps its painted ids: each is listed as the first terrain of
/// the base type it was painted with.
#[test]
fn a_hex_from_another_setting_is_listed_as_the_first_of_its_base_type() {
    let mut d = doc();
    d.run(
        "node.add",
        &json!({ "parent": "/maps/map", "type": "freeform" }),
    )
    .unwrap();
    let painted = Terrains::of(d.tree(), &d.tree().at("/maps/map").unwrap())
        .first_of("water")
        .unwrap()
        .to_string();
    d.run(
        "freeform.paint",
        &json!({ "at": "/maps/map/freeform", "cells": [{ "q": 0, "r": 0, "terrainId": painted }] }),
    )
    .unwrap();
    d.run(
        "palette.use",
        &json!({ "at": "/maps/map", "preset": "Space Opera" }),
    )
    .unwrap();
    let map = d.tree().at("/maps/map").unwrap();
    let water = Terrains::of(d.tree(), &map)
        .first_of("water")
        .unwrap()
        .to_string();
    let theme = super::palette::palette_of(d.tree(), &map)
        .unwrap()
        .id()
        .to_string();
    assert_eq!(stands(d.tree())[&theme][&format!("{painted}|water")], water);
}
