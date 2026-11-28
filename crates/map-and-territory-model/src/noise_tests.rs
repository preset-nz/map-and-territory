//! The noise's hexes (epic 35 story 11a) against the 2025 TypeScript they were ported from.

use rhizome_core::IdSource;
use rhizome_pom::{Document, MemoryStore};
use serde::Deserialize;
use serde_json::json;

use super::derived::Derived;
use super::noise::{derive, Inputs, Perlin};
use super::MapAndTerritory;

type Doc = Document<MapAndTerritory>;

/// What the TypeScript (`createPerlinNoise`, `hexTiles`, the adapter's clamps) produced once for
/// each case: its permutation table and its covered hexes as axial `[q, r, value]`. Written by
/// a throwaway vitest file against the code as it stood before it was deleted for hex noise.
#[derive(Deserialize)]
struct Case {
    name: String,
    seed: String,
    frequency: f64,
    #[serde(rename = "offsetX")]
    offset_x: f64,
    #[serde(rename = "offsetY")]
    offset_y: f64,
    gamma: f64,
    min: f64,
    max: f64,
    size: f64,
    orientation: String,
    paper: (f64, f64),
    perm: Vec<u8>,
    cells: Vec<(i32, i32, f64)>,
}

fn cases() -> Vec<Case> {
    serde_json::from_str(include_str!("noise_fixtures.json")).unwrap()
}

fn inputs(c: &Case) -> Inputs {
    Inputs {
        seed: c.seed.clone(),
        frequency: c.frequency,
        offset_x: c.offset_x,
        offset_y: c.offset_y,
        gamma: c.gamma,
        min: c.min,
        max: c.max,
        paper: c.paper,
        grid_size: c.size,
        flat: c.orientation == "flat",
    }
}

#[test]
fn the_seed_builds_the_typescript_permutation() {
    for c in cases() {
        assert_eq!(Perlin::new(&c.seed).table(), &c.perm[..], "{}", c.name);
    }
}

#[test]
fn the_covered_hexes_are_the_typescript_ones_within_one_grey_level() {
    let mut worst = 0.0f64;
    for c in cases() {
        assert!(c.cells.len() > 50, "{}: a real field", c.name);
        let got = derive(inputs(&c));
        let want: Vec<(i32, i32)> = c.cells.iter().map(|&(q, r, _)| (q, r)).collect();
        let have: Vec<(i32, i32)> = got.q.iter().copied().zip(got.r.iter().copied()).collect();
        assert_eq!(have, want, "{}: same hexes in the same order", c.name);
        for (i, &(_, _, v)) in c.cells.iter().enumerate() {
            let diff = (f64::from(got.v[i]) - v).abs();
            worst = worst.max(diff);
            assert!(
                diff < 1.0 / 255.0,
                "{}: hex {i} is {} not {v}",
                c.name,
                got.v[i]
            );
        }
    }
    // f32 values: the difference is the rounding of a 0..1 number, far under a grey level
    eprintln!("worst difference {worst:e}");
    assert!(worst < 1e-6, "worst {worst}");
}

#[test]
fn the_same_inputs_give_the_same_cells_and_another_seed_others() {
    let c = &cases()[0];
    let a = derive(inputs(c));
    assert_eq!(a, derive(inputs(c)));
    let mut other = inputs(c);
    other.seed.push('x');
    let b = derive(other);
    assert_ne!(a.key, b.key);
    assert_ne!(a.v, b.v);
}

fn run(d: &mut Doc, id: &str, payload: serde_json::Value) {
    d.run(id, &payload).unwrap();
}

fn set(d: &mut Doc, at: &str, key: &str, value: serde_json::Value) {
    run(
        d,
        "value.set",
        json!({ "at": at, "key": key, "value": value }),
    );
}

fn doc() -> Doc {
    let mut d = Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap();
    run(
        &mut d,
        "node.add",
        json!({ "parent": "/maps", "type": "map" }),
    );
    run(
        &mut d,
        "node.add",
        json!({ "parent": "/maps/map", "type": "hex-noise" }),
    );
    d
}

fn noise(d: &Doc) -> super::noise::HexNoise {
    let n = &d.projection().noise;
    assert_eq!(n.len(), 1);
    n.values().next().unwrap().clone()
}

#[test]
fn a_noise_layer_is_derived_with_its_maps_paper_and_grid() {
    let mut d = doc();
    let layer = "/maps/map/hex-noise";
    let before = noise(&d);
    assert!(!before.is_empty());
    assert_eq!(before.q.len(), before.v.len());
    // the default map is 16:10 landscape on a pointy grid of 24
    assert_eq!(before.inputs().paper, (1200.0, 750.0));
    assert_eq!(before.inputs().grid_size, 24.0);
    assert!(!before.inputs().flat);

    // the grey, the mode and the terrain draw; the hexes stay where they were
    set(&mut d, layer, "intensity", json!(0.5));
    set(&mut d, layer, "mode", json!("paint"));
    let second = {
        let palette = d
            .tree()
            .at("/campaign/campaign")
            .unwrap()
            .resolve("palette")
            .unwrap();
        match palette.value("terrains") {
            Some(rhizome_core::Value::Shaped(j)) => j[1]["id"].as_str().unwrap().to_string(),
            other => panic!("{other:?}"),
        }
    };
    set(&mut d, layer, "terrain", json!(second));
    let mut same = noise(&d);
    assert_eq!(same.terrain, second);
    // paint mode carries no tone, and shape mode (`before`) the shading key
    assert!(same.tone.is_empty() && !before.tone.is_empty());
    same.terrain = before.terrain.clone();
    same.tone = before.tone.clone();
    same.grey = before.grey.clone();
    same.shade_key = before.shade_key.clone();
    assert_eq!(same, before);

    set(&mut d, layer, "seed", json!("another"));
    let seeded = noise(&d);
    assert_ne!(seeded.key, before.key);
    assert_ne!(seeded.v, before.v);

    set(&mut d, layer, "min", json!(0.4));
    let banded = noise(&d);
    assert!(banded.len() < seeded.len());
    assert!(banded.v.iter().all(|v| *v >= 0.4));

    set(&mut d, "/maps/map/hexgrid", "orientation", json!("flat"));
    assert!(noise(&d).inputs().flat);
    set(&mut d, "/maps/map/hexgrid", "size", json!(48.0));
    assert!(noise(&d).len() < banded.len());
    set(&mut d, "/maps/map/paper", "orientation", json!("portrait"));
    assert_eq!(noise(&d).inputs().paper, (750.0, 1200.0));
}

#[test]
fn an_edit_elsewhere_keeps_the_noise_it_had() {
    let mut d = doc();
    let before = noise(&d);
    let held = d.projection().noise.values().next().unwrap().q.as_ptr();
    run(
        &mut d,
        "node.add",
        json!({ "parent": "/maps/map", "type": "freeform" }),
    );
    // the same allocation, not a recomputation that happens to agree
    assert_eq!(
        d.projection().noise.values().next().unwrap().q.as_ptr(),
        held
    );
    assert_eq!(noise(&d), before);
}

#[test]
fn the_noise_reaches_the_mirror_with_compact_arrays() {
    let d = doc();
    let v = serde_json::to_value(Derived::of(d.tree())).unwrap();
    let layer = v["noise"].as_object().unwrap().values().next().unwrap();
    assert!(layer["key"].is_string());
    let n = layer["q"].as_array().unwrap().len();
    assert!(n > 100);
    assert_eq!(layer["r"].as_array().unwrap().len(), n);
    assert_eq!(layer["v"].as_array().unwrap().len(), n);
    assert!(layer.get("inputs").is_none());
}
