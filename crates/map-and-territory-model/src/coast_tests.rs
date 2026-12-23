//! The coast kind: `coast.add`, what it draws and when it is worked out again.

use std::collections::BTreeSet;
use std::time::Instant;

use rhizome_core::{IdSource, Value};
use rhizome_pom::{Document, MemoryStore};
use serde_json::{json, Value as Json};

use super::cliffs::{apart, CLOSEST, ROCK_APART, ROCK_MOST, STRIDE};
use super::coast::{Coast, Curve, Region, BAND};
use super::field::{Grid, Hand, Hexes, STEP};
use super::terrain::Terrains;
use super::{Derived, MapAndTerritory};

type Doc = Document<MapAndTerritory>;

const MAP: &str = "/maps/map";
const SOURCE: &str = "/maps/map/freeform";
const COAST: &str = "/maps/map/coast";

fn run(d: &mut Doc, id: &str, p: Json) {
    d.run(id, &p).unwrap();
}

/// Two terrains each side: sand and grass are land, the sea and `brine` are not. No built-in
/// setting has two waters, so `brine` is a third terrain taken out of the land.
fn four(d: &Doc) -> [String; 4] {
    let terrains = Terrains::of(d.tree(), &d.tree().at(MAP).unwrap());
    let dry: Vec<_> = terrains.iter().filter(|t| t.1 != "water").collect();
    let wet: Vec<_> = terrains.iter().filter(|t| t.1 == "water").collect();
    [dry[0].0, dry[1].0, wet[0].0, dry[2].0].map(str::to_string)
}

fn map() -> Doc {
    let mut d = Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap();
    run(
        &mut d,
        "node.add",
        json!({ "parent": "/maps", "type": "map" }),
    );
    run(
        &mut d,
        "node.add",
        json!({ "parent": MAP, "type": "freeform" }),
    );
    d
}

fn grid_of(d: &Doc) -> Grid {
    let inputs = |c: &Coast| c.inputs().grid;
    inputs(shape(&Derived::of(d.tree())))
}

fn shape(derived: &Derived) -> &Coast {
    derived.coast.values().next().expect("a coast is drawn")
}

/// Paints the map's middle: land above a wavy line and on an island, water below, two
/// terrains each side.
fn paint_shore(d: &mut Doc) {
    let cells = shore_cells(d);
    run(d, "freeform.paint", json!({ "at": SOURCE, "cells": cells }));
}

fn shore_cells(d: &Doc) -> Vec<Json> {
    let [sand, grass, sea, brine] = four(d);
    let Some(Value::Float(size)) = value(d, "/maps/map/hexgrid", "size") else {
        panic!("no hex size");
    };
    let g = Grid {
        size,
        flat: false,
        paper: (1200.0, 750.0),
    };
    let mut cells = Vec::new();
    for q in -80..=80 {
        for r in -60..=60 {
            let (x, y) = g.centre((q, r));
            if !(0.0..1200.0).contains(&x) || !(0.0..700.0).contains(&y) {
                continue;
            }
            let edge = 330.0 + 90.0 * (x / 95.0).sin() + 40.0 * (x / 37.0).sin();
            let island = (x - 900.0).hypot(y - 600.0) < 50.0;
            let id = if y < edge || island {
                if x < 500.0 {
                    &sand
                } else {
                    &grass
                }
            } else if x < 700.0 {
                &sea
            } else {
                &brine
            };
            cells.push(json!({ "q": q, "r": r, "terrainId": id }));
        }
    }
    cells
}

fn shore() -> Doc {
    let mut d = map();
    paint_shore(&mut d);
    run(&mut d, "coast.add", json!({ "at": SOURCE }));
    let [sand, grass, ..] = four(&d);
    run(
        &mut d,
        "value.set",
        json!({ "at": COAST, "key": "inside", "value": [sand, grass] }),
    );
    d
}

fn value(d: &Doc, at: &str, key: &str) -> Option<Value> {
    d.tree().at(at).unwrap().value(key)
}

#[test]
fn add_puts_the_coast_straight_above_its_source_with_its_values() {
    let mut d = map();
    paint_shore(&mut d);
    run(&mut d, "hatch.add", json!({ "at": SOURCE }));
    let [sand, grass, sea, third] = four(&d);
    run(&mut d, "coast.add", json!({ "at": SOURCE }));
    let order: Vec<_> = d
        .tree()
        .at(MAP)
        .unwrap()
        .order("layers")
        .iter()
        .map(|n| n.type_name().to_string())
        .collect();
    assert_eq!(order, ["paper", "freeform", "coast", "hatch", "hexgrid"]);
    assert_eq!(
        value(&d, COAST, "name"),
        Some(Value::Text("Coast 01".into()))
    );
    let Some(Value::Shaped(inside)) = value(&d, COAST, "inside") else {
        panic!("no inside");
    };
    // everything painted that isn't water, in the setting's order
    assert_eq!(inside, json!([sand, grass, third]));
    assert_eq!(value(&d, COAST, "sea"), Some(Value::Text(sea)));
    let source = d.tree().at(COAST).unwrap().resolve("source").unwrap();
    assert_eq!(source.path().to_string(), SOURCE);
    assert_eq!(d.tree().undo_label(), Some("Add Coast Layer"));
    d.undo().unwrap();
    assert!(d.tree().at(COAST).is_none());
}

/// The closed curves as polygons, finely.
fn flatten(path: &[Curve]) -> Vec<Vec<(f64, f64)>> {
    path.iter()
        .map(|c| {
            let at = |i: usize| (f64::from(c.points[2 * i]), f64::from(c.points[2 * i + 1]));
            let mut out = Vec::new();
            for s in 0..(c.points.len() / 2 - 1) / 3 {
                let p: Vec<_> = (0..4).map(|k| at(3 * s + k)).collect();
                for step in 0..8 {
                    let t = f64::from(step) / 8.0;
                    let u = 1.0 - t;
                    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    out.push((0..4).fold((0.0, 0.0), |a, k| {
                        (a.0 + w[k] * p[k].0, a.1 + w[k] * p[k].1)
                    }));
                }
            }
            out
        })
        .collect()
}

/// Whether a point is inside the polygons, even-odd, and how near their edge is.
fn against(polygons: &[Vec<(f64, f64)>], (x, y): (f64, f64)) -> (bool, f64) {
    let (mut inside, mut near) = (false, f64::MAX);
    for p in polygons {
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if (a.1 > y) != (b.1 > y) && x < a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1) {
                inside = !inside;
            }
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let length = (dx * dx + dy * dy).max(1e-12);
            let t = (((x - a.0) * dx + (y - a.1) * dy) / length).clamp(0.0, 1.0);
            near = near.min((x - a.0 - t * dx).hypot(y - a.1 - t * dy));
        }
    }
    (inside, near)
}

fn hexes(region: &Region) -> BTreeSet<(i64, i64)> {
    region
        .q
        .iter()
        .zip(&region.r)
        .map(|(&q, &r)| (i64::from(q), i64::from(r)))
        .collect()
}

/// Every sample of the paper lies in a hex of the region it is drawn as, or under the stroke
/// of the coast line, where two edges that run together can differ by a hair.
fn no_sliver(d: &Doc) {
    let derived = Derived::of(d.tree());
    let coast = shape(&derived);
    let grid = coast.inputs().grid;
    let (land, line) = (flatten(&coast.land.path), flatten(&coast.line));
    let regions = [hexes(&coast.land), hexes(&coast.flats), hexes(&coast.sea)];
    let mut y = 0.5;
    while y < grid.paper.1 {
        let mut x = 0.5;
        while x < grid.paper.0 {
            let region = if against(&land, (x, y)).0 {
                0
            } else if !coast.flats.q.is_empty() && against(&line, (x, y)).0 {
                1
            } else {
                2
            };
            let hex = grid.hex_at(x, y);
            assert!(
                regions[region].contains(&hex) || against(&line, (x, y)).1 < coast.width / 2.0,
                "region {region} has nothing at {x} {y}, hex {hex:?}"
            );
            x += 5.3;
        }
        y += 5.3;
    }
}

#[test]
fn every_sample_of_a_region_is_in_one_of_its_hexes() {
    let mut d = shore();
    no_sliver(&d);
    for hand in ["drawn", "scratched"] {
        run(
            &mut d,
            "value.set",
            json!({ "at": MAP, "key": "hand", "value": hand }),
        );
        no_sliver(&d);
    }
    run(
        &mut d,
        "value.set",
        json!({ "at": "/maps/map/hexgrid", "key": "orientation", "value": "flat" }),
    );
    no_sliver(&d);
    // with flats: the brine is uncovered at low water
    let brine = four(&d)[3].clone();
    run(
        &mut d,
        "value.set",
        json!({ "at": COAST, "key": "flats", "value": [brine] }),
    );
    let derived = Derived::of(d.tree());
    assert!(!shape(&derived).flats.q.is_empty());
    assert_ne!(shape(&derived).land.path, shape(&derived).line);
    no_sliver(&d);
}

fn loosen(d: &mut Doc, to: f64) {
    run(
        d,
        "value.set",
        json!({ "at": COAST, "key": "looseness", "value": to }),
    );
}

#[test]
fn a_coast_saved_without_a_looseness_draws_as_one_at_the_default() {
    let mut d = shore();
    // what an older file holds: nothing stored
    assert!(!d.tree().at(COAST).unwrap().is_set("looseness"));
    let old = shape(&Derived::of(d.tree())).clone();
    loosen(&mut d, 0.5);
    let set = shape(&Derived::of(d.tree())).clone();
    assert_eq!((&old.line, &old.land.path), (&set.line, &set.land.path));
    loosen(&mut d, 1.0);
    let loose = Derived::of(d.tree());
    assert_ne!(shape(&loose).line, old.line);
    assert_ne!(shape(&loose).key, old.key);
    d.undo().unwrap();
    assert_eq!(shape(&Derived::of(d.tree())).line, old.line);
}

#[test]
fn no_paper_shows_at_either_end_or_the_middle_of_the_slider() {
    let mut d = shore();
    let brine = four(&d)[3].clone();
    for flats in [json!([]), json!([brine])] {
        run(
            &mut d,
            "value.set",
            json!({ "at": COAST, "key": "flats", "value": flats }),
        );
        for hand in ["clean", "drawn", "scratched"] {
            run(
                &mut d,
                "value.set",
                json!({ "at": MAP, "key": "hand", "value": hand }),
            );
            for loose in [0.0, 0.5, 1.0] {
                loosen(&mut d, loose);
                no_sliver(&d);
            }
        }
    }
}

#[test]
fn the_curves_pass_no_hex_centre() {
    let mut d = shore();
    for hand in ["clean", "scratched"] {
        run(
            &mut d,
            "value.set",
            json!({ "at": MAP, "key": "hand", "value": hand }),
        );
        let grid = grid_of(&d);
        let derived = Derived::of(d.tree());
        let coast = shape(&derived);
        let line = flatten(&coast.line);
        let land = hexes(&coast.land);
        let mut checked = 0;
        for q in -60..=60 {
            for r in -40..=40 {
                let (x, y) = grid.centre((q, r));
                if !(0.0..grid.paper.0).contains(&x) || !(0.0..700.0).contains(&y) {
                    continue;
                }
                let edge = 330.0 + 90.0 * (x / 95.0).sin() + 40.0 * (x / 37.0).sin();
                let dry = y < edge || (x - 900.0).hypot(y - 600.0) < 50.0;
                let (inside, near) = against(&line, (x, y));
                assert_eq!(inside, dry, "{hand} {q} {r}");
                assert!(near > 0.15 * grid.size, "{hand} {q} {r} {near}");
                assert!(!dry || land.contains(&(q, r)));
                checked += 1;
            }
        }
        assert!(checked > 500);
    }
}

/// The terrain ids a region is filled with.
fn terrains(coast: &Coast, region: &Region) -> BTreeSet<String> {
    region
        .fill
        .iter()
        .map(|&f| coast.fills[usize::from(f)].terrain_id.clone())
        .collect()
}

#[test]
fn a_set_sea_is_poured_over_the_water_and_a_blank_one_keeps_each_hex() {
    let mut d = shore();
    let [sand, grass, sea, brine] = four(&d);
    let derived = Derived::of(d.tree());
    let coast = shape(&derived);
    assert_eq!(terrains(coast, &coast.sea), BTreeSet::from([sea.clone()]));
    assert_eq!(terrains(coast, &coast.land), BTreeSet::from([sand, grass]));
    run(
        &mut d,
        "value.set",
        json!({ "at": COAST, "key": "sea", "value": "" }),
    );
    let derived = Derived::of(d.tree());
    let coast = shape(&derived);
    assert_eq!(terrains(coast, &coast.sea), BTreeSet::from([sea, brine]));
    // nothing is painted under the shore: a blank sea is left empty there
    let unpainted = coast.inputs().grid.hex_at(300.0, 740.0);
    assert!(!hexes(&coast.sea).contains(&unpainted));
}

#[test]
fn a_campaign_painted_with_base_types_has_its_coast() {
    let mut d = map();
    // no setting reference: the terrains are the five base types, as such a campaign's are
    let cells: Vec<Json> = (-8..8)
        .flat_map(|q| (-3..3).map(move |r| (q, r)))
        .map(
            |(q, r)| json!({ "q": q, "r": r, "terrainId": if r < 0 { "plains" } else { "water" } }),
        )
        .collect();
    run(&mut d, "palette.use", json!({ "at": MAP }));
    d.edit("Old", |tx| {
        tx.clear_ref(super::CAMPAIGN, "palette")?;
        Ok(())
    })
    .unwrap();
    run(
        &mut d,
        "freeform.paint",
        json!({ "at": SOURCE, "cells": cells }),
    );
    // then it follows a setting, whose ids it doesn't name
    run(
        &mut d,
        "palette.use",
        json!({ "at": MAP, "preset": "Doom Forge" }),
    );
    run(&mut d, "coast.add", json!({ "at": SOURCE }));
    let terrains_ = Terrains::of(d.tree(), &d.tree().at(MAP).unwrap());
    let derived = Derived::of(d.tree());
    let coast = shape(&derived);
    assert_eq!(
        terrains(coast, &coast.land),
        BTreeSet::from([terrains_.first_of("plains").unwrap().to_string()])
    );
    assert_eq!(
        terrains(coast, &coast.sea),
        BTreeSet::from([terrains_.first_of("water").unwrap().to_string()])
    );
    assert!(!coast.line.is_empty());
}

#[test]
fn only_the_topmost_visible_coast_of_a_source_is_drawn() {
    let mut d = shore();
    let drawn = |d: &Doc| -> Vec<String> { Derived::of(d.tree()).coast.into_keys().collect() };
    let first = drawn(&d);
    run(&mut d, "edit.duplicate", json!({ "at": COAST }));
    let both = drawn(&d);
    assert_eq!(both.len(), 1);
    assert_ne!(both, first);
    run(
        &mut d,
        "node.set-visible",
        json!({ "at": "/maps/map/coast-2", "visible": false }),
    );
    assert_eq!(drawn(&d), first);
    run(
        &mut d,
        "node.set-visible",
        json!({ "at": COAST, "visible": false }),
    );
    assert!(drawn(&d).is_empty());
    d.undo().unwrap();
    d.undo().unwrap();
    d.undo().unwrap();
    run(
        &mut d,
        "node.rename",
        json!({ "at": COAST, "name": "Tide" }),
    );
    run(&mut d, "edit.move-earlier", json!({ "at": SOURCE }));
    assert_eq!(drawn(&d), first);
}

#[test]
fn a_deleted_source_leaves_a_coast_that_draws_nothing() {
    let mut d = shore();
    run(&mut d, "edit.delete", json!({ "at": SOURCE }));
    assert!(d.tree().at(COAST).is_some());
    assert!(Derived::of(d.tree()).coast.is_empty());
}

#[test]
fn only_what_changes_the_shape_works_it_out_again() {
    let mut d = shore();
    let [sand, _, _, _] = four(&d);
    let before = Derived::of(d.tree());
    let key = shape(&before).key.clone();
    let again = |d: &Doc| {
        shape(&Derived::reusing(d.tree(), before.clone()))
            .key
            .clone()
    };
    run(
        &mut d,
        "value.set",
        json!({ "at": COAST, "key": "opacity", "value": 0.5 }),
    );
    run(
        &mut d,
        "node.rename",
        json!({ "at": COAST, "name": "Tide" }),
    );
    assert_eq!(again(&d), key);
    run(
        &mut d,
        "freeform.paint",
        json!({ "at": SOURCE, "cells": [{ "q": 0, "r": 20, "terrainId": sand }] }),
    );
    assert_ne!(again(&d), key);
}

fn set_coast(d: &mut Doc, key: &str, to: Json) {
    run(
        d,
        "value.set",
        json!({ "at": COAST, "key": key, "value": to }),
    );
}

/// Points along curves, paper px, a few to each segment.
fn along(curves: &[Curve]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for c in curves {
        let p: Vec<f64> = c.points.iter().map(|&v| f64::from(v)).collect();
        let mut from = (p[0], p[1]);
        for s in p[2..].chunks(6) {
            for k in 0..=8 {
                let t = f64::from(k) / 8.0;
                let u = 1.0 - t;
                let mix = |a, b, c, d| {
                    u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
                };
                out.push((mix(from.0, s[0], s[2], s[4]), mix(from.1, s[1], s[3], s[5])));
            }
            from = (s[4], s[5]);
        }
    }
    out
}

fn nearest(p: (f64, f64), to: &[(f64, f64)]) -> f64 {
    to.iter()
        .map(|q| (p.0 - q.0).hypot(p.1 - q.1))
        .fold(f64::INFINITY, f64::min)
}

fn on_paper(p: &(f64, f64)) -> bool {
    (0.0..1200.0).contains(&p.0) && (0.0..750.0).contains(&p.1)
}

#[test]
fn ripples_run_at_their_distances_out_to_sea() {
    let mut d = shore();
    for loose in [0.0, 0.5, 1.0] {
        loosen(&mut d, loose);
        let derived = Derived::of(d.tree());
        let coast = shape(&derived);
        let size = grid_of(&d).size;
        let line = along(&coast.line);
        assert_eq!(coast.ripples.len(), 4);
        for (ripple, level) in coast.ripples.iter().zip(super::coast::RIPPLES) {
            let points: Vec<_> = along(ripple).into_iter().filter(on_paper).collect();
            assert!(!points.is_empty(), "no ripple at {level}");
            // no loose ends: a ripple goes round, or leaves the paper to do it
            assert!(ripple.iter().all(|c| c.closed), "a stub at {level}");
            for p in points {
                let off = nearest(p, &line) - level * size;
                // one raster step, and what the curve may stray from its contour
                assert!(off.abs() < 3.0 + 2.0, "{off:.1} px off at {level}, {p:?}");
            }
        }
    }
}

#[test]
fn a_narrow_channel_and_a_rock_leave_no_stubs_or_specks() {
    let mut d = shore();
    let size = grid_of(&d).size;
    let sea = four(&d)[2].clone();
    // a creek one hex wide up into the land
    let g = grid_of(&d);
    let creek: Vec<Json> = (0..24)
        .map(|i| {
            let (q, r) = g.hex_at(300.0, 40.0 + 16.0 * f64::from(i));
            json!({ "q": q, "r": r, "terrainId": sea })
        })
        .collect();
    run(
        &mut d,
        "freeform.paint",
        json!({ "at": SOURCE, "cells": creek }),
    );
    let derived = Derived::of(d.tree());
    for ripple in &shape(&derived).ripples {
        for c in ripple {
            assert!(c.closed);
            let round = along(std::slice::from_ref(c))
                .windows(2)
                .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
                .sum::<f64>();
            assert!(round > 2.4 * size, "a speck {round:.0} px round");
        }
    }
}

#[test]
fn wet_sand_keeps_to_where_the_two_waters_are_apart() {
    let mut d = shore();
    let brine = four(&d)[3].clone();
    assert!(shape(&Derived::of(d.tree())).tide.is_empty());
    assert!(shape(&Derived::of(d.tree())).broken.is_empty());
    set_coast(&mut d, "flats", json!([brine]));
    let derived = Derived::of(d.tree());
    let coast = shape(&derived);
    let size = grid_of(&d).size;
    let (line, tide) = (along(&coast.line), along(&coast.tide));
    assert!(!tide.is_empty() && coast.broken.len() > 4);
    for p in along(&coast.broken).into_iter().filter(on_paper) {
        // by way of the point, the two edges are at least half a hex apart
        let apart = nearest(p, &line) + nearest(p, &tide);
        assert!(apart > 0.5 * size - 3.0, "{apart:.1} px apart at {p:?}");
    }
    // wet sand is the flats' own, waves or none
    set_coast(&mut d, "waves", json!("none"));
    let quiet = Derived::of(d.tree());
    assert_eq!(shape(&quiet).broken, coast.broken);
    assert!(shape(&quiet).ripples.is_empty());
}

#[test]
fn the_dashes_stay_put_when_a_distant_hex_is_painted() {
    let mut d = shore();
    let [sand, _, _, brine] = four(&d);
    set_coast(&mut d, "flats", json!([brine]));
    let far = |curves: &[Curve]| -> Vec<(f64, f64)> {
        along(curves)
            .into_iter()
            .filter(|p| on_paper(p) && p.0 > 900.0)
            .collect()
    };
    let was = far(&shape(&Derived::of(d.tree())).broken);
    let (q, r) = grid_of(&d).hex_at(100.0, 360.0);
    run(
        &mut d,
        "freeform.paint",
        json!({ "at": SOURCE, "cells": [{ "q": q, "r": r, "terrainId": sand }] }),
    );
    let now = far(&shape(&Derived::of(d.tree())).broken);
    assert!(!was.is_empty());
    for p in &was {
        assert!(nearest(*p, &now) < 2.0, "a dash moved at {p:?}");
    }
}

#[test]
fn without_flats_or_waves_the_coast_is_as_it_was_before_them() {
    let mut d = shore();
    let with = Derived::of(d.tree());
    assert_eq!(shape(&with), shape(&Derived::of(d.tree())), "same paths");
    set_coast(&mut d, "waves", json!("none"));
    let without = Derived::of(d.tree());
    let json = serde_json::to_value(shape(&without)).unwrap();
    let keys: BTreeSet<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let before = [
        "again", "fills", "flats", "key", "land", "line", "sea", "source", "width",
    ];
    assert!(keys.iter().all(|k| before.contains(k)), "{keys:?}");
    assert_eq!(shape(&without).line, shape(&with).line);
    assert_eq!(shape(&without).land, shape(&with).land);
    assert_ne!(shape(&without).key, shape(&with).key);
}

type Stroke = [f64; 5];

fn strokes(d: &Doc) -> Vec<Stroke> {
    shape(&Derived::of(d.tree()))
        .hachures
        .as_chunks::<STRIDE>()
        .0
        .iter()
        .map(|s| s.map(f64::from))
        .collect()
}

fn length(s: &Stroke) -> f64 {
    (s[2] - s[0]).hypot(s[3] - s[1])
}

/// Land to the north with a point one hex wide running out of it and a creek one hex wide
/// running into it, and a round island: sharp corners both ways, and shores facing all round.
/// All of one terrain, which is the cliff.
fn corners() -> Doc {
    let mut d = map();
    let [_, grass, ..] = four(&d);
    let Some(Value::Float(size)) = value(&d, "/maps/map/hexgrid", "size") else {
        panic!("no hex size");
    };
    let g = Grid {
        size,
        flat: false,
        paper: (1200.0, 750.0),
    };
    let mut cells = Vec::new();
    for q in -80..=80 {
        for r in -60..=60 {
            let (x, y) = g.centre((q, r));
            if !(0.0..1200.0).contains(&x) || !(0.0..750.0).contains(&y) {
                continue;
            }
            let point = (x - 300.0).abs() < size && (300.0..450.0).contains(&y);
            let creek = (x - 700.0).abs() < size && y > 150.0;
            let island = (x - 950.0).hypot(y - 550.0) < 100.0;
            if (y < 300.0 && !creek) || point || island {
                cells.push(json!({ "q": q, "r": r, "terrainId": grass }));
            }
        }
    }
    run(
        &mut d,
        "freeform.paint",
        json!({ "at": SOURCE, "cells": cells }),
    );
    run(&mut d, "coast.add", json!({ "at": SOURCE }));
    set_coast(&mut d, "cliffs", json!(grass));
    d
}

#[test]
fn hachures_stand_only_where_the_cliff_terrain_is_behind_the_shore() {
    let mut d = shore();
    let [_, grass, _, brine] = four(&d);
    assert!(strokes(&d).is_empty());
    let json = serde_json::to_value(shape(&Derived::of(d.tree()))).unwrap();
    assert!(json.get("hachures").is_none(), "nothing extra when blank");
    set_coast(&mut d, "cliffs", json!(brine));
    let ids = four(&d);
    set_coast(&mut d, "inside", json!(ids[..1]));
    assert!(!strokes(&d).is_empty(), "a cliff is land, ticked or not");

    // grass is the land east of x = 500 and the island
    set_coast(&mut d, "inside", json!(ids[..2]));
    set_coast(&mut d, "cliffs", json!(grass));
    let all = strokes(&d);
    let size = grid_of(&d).size;
    assert!(all.len() > 40, "{}", all.len());
    for s in &all {
        assert!(s[2] > 500.0 - 1.5 * size, "a stroke on the sand: {s:?}");
    }
    assert!(all.iter().any(|s| s[3] > 540.0), "none round the island");
}

#[test]
fn no_two_strokes_crowd_at_a_sharp_point_or_in_a_creek() {
    let mut d = corners();
    let size = grid_of(&d).size;
    for loose in [0.0, 0.5, 1.0] {
        loosen(&mut d, loose);
        let all = strokes(&d);
        let near = |x: f64, y: f64| {
            all.iter()
                .filter(|s| (s[2] - x).hypot(s[3] - y) < 3.0 * size)
                .count()
        };
        assert!(near(300.0, 440.0) > 3, "the point at {loose}");
        assert!(near(700.0, 160.0) > 3, "the creek's head at {loose}");
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                let gap = apart(((a[0], a[1]), (a[2], a[3])), ((b[0], b[1]), (b[2], b[3])));
                // the ends are kept to tenths
                assert!(gap > CLOSEST * size - 0.15, "{gap} at {loose}: {a:?} {b:?}");
            }
        }
    }
}

#[test]
fn strokes_facing_away_from_the_sun_are_longer_and_heavier() {
    let d = corners();
    let island: Vec<Stroke> = strokes(&d)
        .into_iter()
        .filter(|s| (s[2] - 950.0).hypot(s[3] - 550.0) < 150.0)
        .collect();
    let mean = |east: f64| {
        let side: Vec<&Stroke> = island
            .iter()
            .filter(|s| east * (s[2] - s[0]) / length(s) > 0.7)
            .collect();
        assert!(side.len() > 2);
        let n = side.len() as f64;
        (
            side.iter().map(|s| length(s)).sum::<f64>() / n,
            side.iter().map(|s| s[4]).sum::<f64>() / n,
        )
    };
    // the sun is in the west
    let (lit, shaded) = (mean(-1.0), mean(1.0));
    assert!(shaded.0 > lit.0 * 1.2, "{lit:?} {shaded:?}");
    assert!(shaded.1 > lit.1 * 1.2, "{lit:?} {shaded:?}");
}

#[test]
fn the_strokes_stay_put_when_a_distant_hex_is_painted() {
    let mut d = corners();
    let before = strokes(&d);
    assert_eq!(before, strokes(&d), "the same document, the same strokes");
    let [_, grass, ..] = four(&d);
    let (q, r) = grid_of(&d).hex_at(80.0, 650.0);
    run(
        &mut d,
        "freeform.paint",
        json!({ "at": SOURCE, "cells": [{ "q": q, "r": r, "terrainId": grass }] }),
    );
    let after = strokes(&d);
    assert_ne!(before, after, "the new rock is a cliff");
    let far = |all: &[Stroke]| -> Vec<Stroke> {
        all.iter()
            .copied()
            .filter(|s| (s[2] - 80.0).hypot(s[3] - 650.0) > 150.0)
            .collect()
    };
    assert_eq!(far(&before), far(&after));
}

/// The whole layer on a 16:10 map at hex size 24: reading the source, both fields, the
/// regions, the curves and the projection's JSON.
#[test]
#[ignore = "a measurement: cargo test --release coast_timing -- --ignored --nocapture"]
fn coast_timing_layer() {
    let mut d = shore();
    run(
        &mut d,
        "value.set",
        json!({ "at": "/maps/map/hexgrid", "key": "size", "value": 24.0 }),
    );
    let [_, grass, _, brine] = four(&d);
    set_coast(&mut d, "cliffs", json!(grass));
    let ids = four(&d);
    set_coast(&mut d, "inside", json!(ids[..2]));
    for (flat, flats) in [(false, false), (true, false), (false, true), (true, true)] {
        let list = if flats { json!([brine]) } else { json!([]) };
        set_coast(&mut d, "flats", list);
        let flats = if flats { " flats" } else { "" };
        let orientation = if flat { "flat" } else { "pointy" };
        run(
            &mut d,
            "value.set",
            json!({ "at": "/maps/map/hexgrid", "key": "orientation", "value": orientation }),
        );
        for hand in [Hand::Clean, Hand::Scratched] {
            let name = if hand == Hand::Clean {
                "clean"
            } else {
                "scratched"
            };
            run(
                &mut d,
                "value.set",
                json!({ "at": MAP, "key": "hand", "value": name }),
            );
            for loose in [0.0, 0.5, 1.0] {
                loosen(&mut d, loose);
                let mut times = Vec::new();
                let mut bytes = 0;
                for _ in 0..50 {
                    let start = Instant::now();
                    let derived = Derived::of(d.tree());
                    let json = serde_json::to_string(&derived.coast).unwrap();
                    times.push(start.elapsed().as_secs_f64() * 1000.0);
                    bytes = json.len();
                }
                times.sort_by(f64::total_cmp);
                println!(
                    "{orientation}{flats} {name} looseness {loose}: p50 {:.1} ms, p90 {:.1} ms, {:.0} KB",
                    times[25],
                    times[44],
                    bytes as f64 / 1000.0
                );
            }
        }
    }
}

/// The shore as the webview's hatch tests read it (`src/test/render/hatch-coast.test.ts`): the
/// painted hexes and what the coast derives from them, before and after the edits a re-hatch has
/// to follow. Written again after a change to the coast's shape.
#[test]
#[ignore = "writes src/test/render/fixtures/hatch-shore.json"]
fn writes_the_hatch_fixture() {
    let mut d = map();
    run(
        &mut d,
        "value.set",
        json!({ "at": "/maps/map/hexgrid", "key": "size", "value": 32.0 }),
    );
    paint_shore(&mut d);
    run(&mut d, "coast.add", json!({ "at": SOURCE }));
    let [sand, grass, _, brine] = four(&d);
    run(
        &mut d,
        "value.set",
        json!({ "at": COAST, "key": "inside", "value": [sand, grass] }),
    );
    let mut cells = serde_json::Map::new();
    for c in shore_cells(&d) {
        cells.insert(
            format!("{},{}", c["q"], c["r"]),
            json!({ "terrainId": c["terrainId"] }),
        );
    }
    // only one shape carries ripples: they are long, and the hatch tests don't read them
    set_coast(&mut d, "waves", json!("none"));
    let grid = grid_of(&d);
    let now = |d: &Doc| serde_json::to_value(shape(&Derived::of(d.tree()))).unwrap();
    let mut shapes = serde_json::Map::new();
    shapes.insert("base".into(), now(&d));
    // one hex of land out into the sea, off the middle of the coast
    let edge = |x: f64| 330.0 + 90.0 * (x / 95.0).sin() + 40.0 * (x / 37.0).sin();
    let spit = grid.hex_at(420.0, edge(420.0) + 20.0);
    run(
        &mut d,
        "freeform.paint",
        json!({ "at": SOURCE, "cells": [{ "q": spit.0, "r": spit.1, "terrainId": sand }] }),
    );
    shapes.insert("painted".into(), now(&d));
    let mut painted = cells.clone();
    painted.insert(
        format!("{},{}", spit.0, spit.1),
        json!({ "terrainId": sand }),
    );
    d.undo().unwrap();
    for (name, loose) in [("tight", 0.0), ("loose", 1.0)] {
        loosen(&mut d, loose);
        shapes.insert(name.into(), now(&d));
    }
    loosen(&mut d, 0.5);
    run(
        &mut d,
        "value.set",
        json!({ "at": COAST, "key": "flats", "value": [brine] }),
    );
    shapes.insert("flats".into(), now(&d));
    set_coast(&mut d, "waves", json!("ripple"));
    shapes.insert("waves".into(), now(&d));
    // the cliff strokes by themselves: the rest of their shape is `base`
    set_coast(&mut d, "flats", json!([]));
    set_coast(&mut d, "cliffs", json!(grass));
    let hachures = now(&d)["hachures"].clone();
    let out = json!({
        "paper": { "w": grid.paper.0, "h": grid.paper.1 },
        "hexSize": grid.size,
        "terrains": { "sand": sand, "grass": grass, "brine": brine },
        "cells": cells,
        "paintedCells": painted,
        "shapes": shapes,
        "hachures": hachures,
    });
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/test/render/fixtures/hatch-shore.json"
    );
    std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()).unwrap();
    std::fs::write(path, format!("{out}\n")).unwrap();
}

#[test]
fn a_hatch_added_to_a_coasted_layer_goes_over_the_coast() {
    let mut d = shore();
    run(&mut d, "coast.add", json!({ "at": SOURCE }));
    run(&mut d, "hatch.add", json!({ "at": SOURCE }));
    let order: Vec<String> = d
        .tree()
        .at("/maps/map")
        .unwrap()
        .order("layers")
        .iter()
        .map(|l| l.type_name().to_string())
        .collect();
    let at = |kind: &str| order.iter().position(|k| k == kind).unwrap();
    assert!(at("hatch") > at("coast"), "{order:?}");
}

// --- the terrain edge (epic 41 story 1) ---------------------------------------------------

const EDGE: &str = "/maps/map/terrain-edge";

/// The hexes within `radius` of `c`.
fn disc((q, r): (i64, i64), radius: i64) -> impl Iterator<Item = (i64, i64)> {
    (-radius..=radius).flat_map(move |a| {
        ((-radius).max(-a - radius)..=radius.min(radius - a)).map(move |b| (q + a, r + b))
    })
}

/// Four round floors one above the other in sand, the top one with a door hex out of its east
/// side and the lowest two joined by a passage one hex wide, all in a sea.
fn floors() -> (Doc, Grid, BTreeSet<(i64, i64)>) {
    let mut d = map();
    run(
        &mut d,
        "value.set",
        json!({ "at": "/maps/map/hexgrid", "key": "size", "value": 20.0 }),
    );
    let [sand, _, sea, _] = four(&d);
    let g = Grid {
        size: 20.0,
        flat: false,
        paper: (1200.0, 750.0),
    };
    let at = |x, y| g.hex_at(x, y);
    let mut floor = BTreeSet::new();
    for (x, y) in [
        (200.0, 150.0),
        (600.0, 150.0),
        (300.0, 500.0),
        (600.0, 500.0),
    ] {
        floor.extend(disc(at(x, y), 3));
    }
    let top = at(200.0, 150.0);
    floor.insert((top.0 + 4, top.1));
    let (from, to) = (at(300.0, 500.0), at(600.0, 500.0));
    assert_eq!(from.1, to.1, "one row, so the passage is straight");
    floor.extend((from.0..to.0).map(|q| (q, from.1)));
    let mut cells = Vec::new();
    for q in -40..=60 {
        for r in -20..=30 {
            let (x, y) = g.centre((q, r));
            if (0.0..1200.0).contains(&x) && (0.0..750.0).contains(&y) {
                let id = if floor.contains(&(q, r)) { &sand } else { &sea };
                cells.push(json!({ "q": q, "r": r, "terrainId": id }));
            }
        }
    }
    run(
        &mut d,
        "freeform.paint",
        json!({ "at": SOURCE, "cells": cells }),
    );
    run(&mut d, "terrain-edge.add", json!({ "at": SOURCE }));
    (d, g, floor)
}

#[test]
fn a_terrain_edge_lands_above_its_source_with_the_dry_terrains_as_floor() {
    let (d, ..) = floors();
    let order: Vec<_> = d
        .tree()
        .at(MAP)
        .unwrap()
        .order("layers")
        .iter()
        .map(|n| n.type_name().to_string())
        .collect();
    assert_eq!(order, ["paper", "freeform", "terrain-edge", "hexgrid"]);
    let [sand, ..] = four(&d);
    assert_eq!(
        value(&d, EDGE, "inside"),
        Some(Value::Shaped(json!([sand])))
    );
    let source = d.tree().at(EDGE).unwrap().resolve("source").unwrap();
    assert_eq!(source.path().to_string(), SOURCE);
    assert_eq!(d.tree().undo_label(), Some("Add Terrain Edge Layer"));
}

#[test]
fn every_floor_has_its_wall_and_every_hex_centre_keeps_its_side() {
    for hand in ["clean", "drawn", "scratched"] {
        let (mut d, g, floor) = floors();
        run(
            &mut d,
            "value.set",
            json!({ "at": MAP, "key": "hand", "value": hand }),
        );
        let derived = Derived::of(d.tree());
        let edge = shape(&derived);
        // three loops: the lowest two floors are one, through their passage
        assert_eq!(edge.line.len(), 3, "{hand}");
        let wall = flatten(&edge.line);
        let band = flatten(&edge.band);
        for q in -40..=60 {
            for r in -20..=30 {
                let c = g.centre((q, r));
                if !(0.0..1200.0).contains(&c.0) || !(0.0..750.0).contains(&c.1) {
                    continue;
                }
                let inside = floor.contains(&(q, r));
                assert_eq!(against(&wall, c).0, inside, "({q}, {r}) {hand}");
                if inside {
                    assert!(against(&band, c).0, "the band lies under the floor");
                }
            }
        }
        // the band reaches its distance out from the wall, and no further
        for &p in &along(&edge.band) {
            if on_paper(&p) {
                let off = against(&wall, p).1;
                assert!((off - BAND * g.size).abs() < STEP * 1.5, "{off}");
            }
        }
    }
}

#[test]
fn the_topmost_of_a_coast_and_a_terrain_edge_is_drawn() {
    let (mut d, ..) = floors();
    run(&mut d, "coast.add", json!({ "at": SOURCE }));
    // the coast went straight above the source, so under the terrain edge
    let derived = Derived::of(d.tree());
    assert_eq!(derived.coast.len(), 1);
    assert!(!shape(&derived).band.is_empty());
    set_coast_at(&mut d, EDGE, "visible", json!(false));
    let derived = Derived::of(d.tree());
    assert_eq!(derived.coast.len(), 1);
    assert!(shape(&derived).band.is_empty(), "the coast, with no band");
}

#[test]
fn a_hatch_added_to_a_walled_layer_goes_over_the_terrain_edge() {
    let (mut d, ..) = floors();
    run(&mut d, "hatch.add", json!({ "at": SOURCE }));
    let order: Vec<_> = d
        .tree()
        .at(MAP)
        .unwrap()
        .order("layers")
        .iter()
        .map(|n| n.type_name().to_string())
        .collect();
    assert_eq!(order[2..4], ["terrain-edge", "hatch"]);
}

fn set_coast_at(d: &mut Doc, at: &str, key: &str, to: Json) {
    run(d, "value.set", json!({ "at": at, "key": key, "value": to }));
}

/// `floors` with its lower left floor flooded: a second water terrain, painted over it and
/// ticked as floor. Returns that floor's hexes too.
fn flooded() -> (Doc, Grid, Hexes, Hexes) {
    let (mut d, g, floor) = floors();
    let [sand, _, _, pool] = four(&d);
    run(
        &mut d,
        "setting.make-ours",
        json!({ "at": MAP, "name": "Ours" }),
    );
    run(
        &mut d,
        "setting.set-terrain",
        json!({ "at": "/themes/ours", "id": pool, "key": "baseType", "value": "water" }),
    );
    let wet: BTreeSet<_> = disc(g.hex_at(300.0, 500.0), 3).collect();
    let cells: Vec<_> = wet
        .iter()
        .map(|&(q, r)| json!({ "q": q, "r": r, "terrainId": pool }))
        .collect();
    run(
        &mut d,
        "freeform.paint",
        json!({ "at": SOURCE, "cells": cells }),
    );
    set_coast_at(&mut d, EDGE, "inside", json!([sand, pool]));
    (d, g, floor, wet)
}

#[test]
fn water_marks_keep_to_water_hexes_on_their_own_side_of_the_wall() {
    for hand in ["clean", "drawn", "scratched"] {
        let (mut d, g, floor, wet) = flooded();
        set_coast_at(&mut d, MAP, "hand", json!(hand));
        let derived = Derived::of(d.tree());
        let edge = shape(&derived);
        let wall = flatten(&edge.line);
        assert!(edge.marks.len() > 10, "{hand}: {}", edge.marks.len());
        assert!(edge.strays.len() > 10, "{hand}: {}", edge.strays.len());
        for p in along(&edge.marks) {
            assert!(wet.contains(&g.hex_at(p.0, p.1)), "{hand}: {p:?}");
            let (inside, off) = against(&wall, p);
            assert!(inside && off > 0.15 * g.size, "{hand}: {p:?} {off}");
        }
        for p in along(&edge.strays) {
            assert!(!floor.contains(&g.hex_at(p.0, p.1)), "{hand}: {p:?}");
            let (inside, off) = against(&wall, p);
            assert!(!inside && off > BAND * g.size, "{hand}: {p:?} {off}");
        }
        let again = Derived::of(d.tree());
        assert_eq!(edge.marks, shape(&again).marks, "seeded");
        assert_eq!(edge.strays, shape(&again).strays, "seeded");
    }
}

#[test]
fn a_dry_floor_has_no_rows_and_a_coast_no_floor() {
    let (mut d, ..) = floors();
    let derived = Derived::of(d.tree());
    assert!(shape(&derived).marks.is_empty());
    assert!(!shape(&derived).strays.is_empty());
    run(&mut d, "coast.add", json!({ "at": SOURCE }));
    set_coast_at(&mut d, EDGE, "visible", json!(false));
    let derived = Derived::of(d.tree());
    let coast = shape(&derived);
    assert!(coast.floor.is_none() && coast.strays.is_empty());
}

/// Twice the signed area of a loop.
fn turn(p: &[(f64, f64)]) -> f64 {
    (0..p.len())
        .map(|i| (p[i], p[(i + 1) % p.len()]))
        .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
        .sum()
}

#[test]
fn a_floor_round_a_pillar_runs_the_other_way_so_floors_add_up() {
    let (mut d, g, _) = floors();
    let [_, _, sea, _] = four(&d);
    let (q, r) = g.hex_at(600.0, 150.0);
    run(
        &mut d,
        "freeform.paint",
        json!({ "at": SOURCE, "cells": [{ "q": q, "r": r, "terrainId": sea }] }),
    );
    let derived = Derived::of(d.tree());
    let loops = flatten(&shape(&derived).floor.as_ref().unwrap().path);
    let holes = loops.iter().filter(|l| turn(l) < 0.0).count();
    assert_eq!((loops.len() - holes, holes), (3, 1));
}

#[test]
fn the_floor_is_the_inside_of_the_wall_and_moves_with_the_paint() {
    let (mut d, g, floor) = floors();
    let derived = Derived::of(d.tree());
    let edge = shape(&derived);
    let kept = edge.floor.as_ref().expect("a floor");
    let hexes: BTreeSet<(i64, i64)> = kept
        .q
        .iter()
        .zip(&kept.r)
        .map(|(&q, &r)| (q.into(), r.into()))
        .collect();
    assert_eq!(hexes, floor);
    let (inner, wall) = (flatten(&kept.path), flatten(&edge.line));
    for p in along(&kept.path) {
        let (inside, off) = against(&wall, p);
        assert!(
            inside && off > 0.05 * g.size && off < 0.25 * g.size,
            "{p:?} {off}"
        );
    }
    for &h in &floor {
        assert!(against(&inner, g.centre(h)).0, "{h:?}");
    }
    let key = edge.key.clone();
    let more = g.hex_at(900.0, 300.0);
    let [sand, ..] = four(&d);
    run(
        &mut d,
        "freeform.paint",
        json!({ "at": SOURCE, "cells": [{ "q": more.0, "r": more.1, "terrainId": sand }] }),
    );
    let derived = Derived::of(d.tree());
    assert_ne!(shape(&derived).key, key);
    assert!(shape(&derived).floor.as_ref().unwrap().q.len() == floor.len() + 1);
}

/// The terrain edge on the whole of `floors`, timed.
#[test]
#[ignore = "a measurement: cargo test --release terrain_edge_timing -- --ignored --nocapture"]
fn terrain_edge_timing() {
    let (mut d, ..) = flooded();
    for hand in ["clean", "drawn", "scratched"] {
        run(
            &mut d,
            "value.set",
            json!({ "at": MAP, "key": "hand", "value": hand }),
        );
        let mut times = Vec::new();
        let mut bytes = 0;
        for _ in 0..30 {
            let start = Instant::now();
            let derived = Derived::of(d.tree());
            let json = serde_json::to_string(&derived.coast).unwrap();
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            bytes = json.len();
        }
        times.sort_by(f64::total_cmp);
        println!(
            "{hand}: p50 {:.1} ms, p90 {:.1} ms, {:.0} KB",
            times[15],
            times[26],
            bytes as f64 / 1000.0
        );
    }
}

// --- the wall's hachures (epic 41 story 2) ------------------------------------------------

#[test]
fn every_wall_stroke_starts_on_the_line_and_ends_outside_it_in_the_band() {
    for hand in ["clean", "drawn", "scratched"] {
        let (mut d, g, _) = floors();
        run(
            &mut d,
            "value.set",
            json!({ "at": MAP, "key": "hand", "value": hand }),
        );
        let derived = Derived::of(d.tree());
        let (wall, band) = (
            flatten(&shape(&derived).line),
            flatten(&shape(&derived).band),
        );
        let all = strokes(&d);
        assert!(all.len() > 200, "{hand}: {}", all.len());
        for s in &all {
            let (foot, tip) = ((s[0], s[1]), (s[2], s[3]));
            assert!(against(&wall, foot).1 < 1.5, "{hand}: off the line: {s:?}");
            let (inside, off) = against(&wall, tip);
            assert!(!inside && off > 0.2 * g.size, "{hand}: {s:?}");
            assert!(against(&band, tip).0, "{hand}: past the band: {s:?}");
            assert!(length(s) <= (ROCK_MOST * g.size) + 0.15, "{s:?}");
            // nowhere along it does it come back to a wall
            for t in [0.5, 0.75, 1.0] {
                let p = (foot.0 + (tip.0 - foot.0) * t, foot.1 + (tip.1 - foot.1) * t);
                let (inside, off) = against(&wall, p);
                assert!(!inside && off > 0.4 * t * length(s), "{hand}: {s:?}");
            }
        }
    }
}

#[test]
fn wall_strokes_keep_apart_at_the_door_and_the_passage() {
    let (d, g, _) = floors();
    let all = strokes(&d);
    // the door's tip, a sharp corner outwards; the passage's mouth, a sharp one inwards
    let door = g.centre({
        let (q, r) = g.hex_at(200.0, 150.0);
        (q + 4, r)
    });
    let mouth = g.centre({
        let (q, r) = g.hex_at(300.0, 500.0);
        (q + 4, r)
    });
    for (name, at) in [("door", door), ("mouth", mouth)] {
        let near = all
            .iter()
            .filter(|s| (s[0] - at.0).hypot(s[1] - at.1) < 3.0 * g.size)
            .count();
        assert!(near > 3, "{name}: {near}");
    }
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            let gap = apart(((a[0], a[1]), (a[2], a[3])), ((b[0], b[1]), (b[2], b[3])));
            assert!(gap > ROCK_APART * g.size - 0.15, "{gap}: {a:?} {b:?}");
        }
    }
}

#[test]
fn wall_strokes_are_longer_on_the_shaded_side_and_the_same_every_time() {
    let (d, ..) = floors();
    let all = strokes(&d);
    assert_eq!(all, strokes(&d), "the same document, the same strokes");
    let mean = |east: f64| {
        let side: Vec<f64> = all
            .iter()
            .filter(|s| east * (s[2] - s[0]) / length(s) > 0.7)
            .map(length)
            .collect();
        assert!(side.len() > 20);
        side.iter().sum::<f64>() / side.len() as f64
    };
    // the sun is in the west
    let (lit, shaded) = (mean(-1.0), mean(1.0));
    assert!(shaded > lit * 1.15, "{lit} {shaded}");
}

// --- in a view (epic 37 story 3) ---------------------------------------------------------

const VIEW: &str = "/maps/map-2";

/// A painted shore with sand dry at high water and grass a flat, hatched, and a view of it.
fn tides(hand: &str, looseness: f64) -> Doc {
    let mut d = shore();
    let [sand, grass, ..] = four(&d);
    for (key, value) in [
        ("inside", json!([sand])),
        ("flats", json!([grass])),
        ("looseness", json!(looseness)),
    ] {
        run(
            &mut d,
            "value.set",
            json!({ "at": COAST, "key": key, "value": value }),
        );
    }
    run(
        &mut d,
        "value.set",
        json!({ "at": MAP, "key": "hand", "value": hand }),
    );
    run(&mut d, "hatch.add", json!({ "at": SOURCE }));
    run(&mut d, "map.add-view", json!({ "at": MAP }));
    d
}

fn map_id(d: &Doc, at: &str) -> String {
    d.tree().at(at).unwrap().id().to_string()
}

/// What `map` draws over the source.
fn edge_of(d: &Doc, map: &str) -> Coast {
    let derived = Derived::of(d.tree());
    let shapes = match derived.view_coast.get(&map_id(d, map)) {
        Some(m) => m,
        None => &derived.coast,
    };
    assert_eq!(shapes.len(), 1);
    shapes.values().next().unwrap().clone()
}

/// The path of the view's own layer of `kind`.
fn own(d: &Doc, kind: &str) -> String {
    d.tree()
        .at(VIEW)
        .unwrap()
        .order("layers")
        .iter()
        .find(|n| n.type_name() == kind)
        .unwrap()
        .path()
        .to_string()
}

fn kinds(d: &Doc, map: &str) -> Vec<&'static str> {
    super::views::stack(&d.tree().at(map).unwrap())
        .iter()
        .map(|n| match n.type_name() {
            "freeform" => "freeform",
            "coast" => "coast",
            "hatch" => "hatch",
            "hexgrid" => "hexgrid",
            "paper" => "paper",
            _ => "other",
        })
        .collect()
}

#[test]
fn a_views_coast_shores_on_the_bases_high_water_line() {
    for (hand, looseness) in [
        ("clean", 0.5),
        ("scratched", 0.5),
        ("drawn", 0.9),
        ("clean", 0.0),
    ] {
        let mut d = tides(hand, looseness);
        let base = edge_of(&d, MAP);
        assert_eq!(edge_of(&d, VIEW), base, "a new view draws the base's coast");
        run(&mut d, "coast.add", json!({ "at": SOURCE, "view": VIEW }));
        let high = edge_of(&d, VIEW);
        assert_eq!(high.line, base.land.path, "{hand} {looseness}");
        assert_eq!(high.land.path, base.land.path);
        assert!(high.flats.q.is_empty());
        assert_ne!(high.line, base.line);
        // the webview reads it by this name
        let sent = serde_json::to_value(Derived::of(d.tree())).unwrap();
        assert!(sent["viewCoast"][map_id(&d, VIEW)].is_object());
        // and the base still draws its own
        assert_eq!(edge_of(&d, MAP), base);
    }
}

#[test]
fn a_coast_added_in_a_view_goes_above_the_bases_in_one_step() {
    let mut d = tides("clean", 0.5);
    let base = kinds(&d, MAP);
    run(&mut d, "coast.add", json!({ "at": SOURCE, "view": VIEW }));
    assert_eq!(kinds(&d, MAP), base, "the base is untouched");
    assert_eq!(
        kinds(&d, VIEW),
        ["paper", "freeform", "coast", "coast", "hatch", "hexgrid"]
    );
    let coast = own(&d, "coast");
    let added = d.tree().at(&*coast).unwrap();
    assert_eq!(added.resolve("above").unwrap().path().to_string(), COAST);
    assert_eq!(value(&d, &coast, "flats"), Some(Value::Shaped(json!([]))));
    d.undo().unwrap();
    assert_eq!(kinds(&d, VIEW), base);
    assert_eq!(kinds(&d, MAP), base);
}

#[test]
fn hiding_a_views_coast_brings_the_bases_back_and_painting_changes_both() {
    let mut d = tides("clean", 0.5);
    run(&mut d, "coast.add", json!({ "at": SOURCE, "view": VIEW }));
    let coast = own(&d, "coast");
    run(
        &mut d,
        "node.set-visible",
        json!({ "at": coast, "visible": false }),
    );
    assert_eq!(edge_of(&d, VIEW), edge_of(&d, MAP));
    run(
        &mut d,
        "node.set-visible",
        json!({ "at": coast, "visible": true }),
    );
    let (base, view) = (edge_of(&d, MAP), edge_of(&d, VIEW));
    let [sand, ..] = four(&d);
    run(
        &mut d,
        "freeform.paint",
        json!({ "at": SOURCE, "cells": [{ "q": 20, "r": 20, "terrainId": sand }] }),
    );
    assert_ne!(edge_of(&d, MAP).key, base.key);
    assert_ne!(edge_of(&d, VIEW).key, view.key);
}

#[test]
fn a_hatch_added_in_a_view_lands_over_the_edge_it_draws() {
    let mut d = tides("clean", 0.5);
    let base = kinds(&d, MAP);
    run(&mut d, "hatch.add", json!({ "at": SOURCE, "view": VIEW }));
    assert_eq!(kinds(&d, MAP), base);
    let hatch = own(&d, "hatch");
    let added = d.tree().at(&*hatch).unwrap();
    assert_eq!(added.resolve("above").unwrap().path().to_string(), COAST);
    assert_eq!(added.resolve("source").unwrap().path().to_string(), SOURCE);
    run(
        &mut d,
        "terrain-edge.add",
        json!({ "at": SOURCE, "view": VIEW }),
    );
    let edge = own(&d, "terrain-edge");
    let added = d.tree().at(&*edge).unwrap();
    assert_eq!(added.resolve("above").unwrap().path().to_string(), COAST);
}

#[test]
fn a_duplicated_view_reads_the_same_base_layer() {
    let mut d = tides("clean", 0.5);
    run(&mut d, "coast.add", json!({ "at": SOURCE, "view": VIEW }));
    run(&mut d, "edit.duplicate", json!({ "at": VIEW }));
    let derived = Derived::of(d.tree());
    assert_eq!(derived.view_coast.len(), 2);
    let copies: Vec<_> = derived
        .view_coast
        .values()
        .map(|m| m.values().next().unwrap())
        .collect();
    assert_eq!(copies[0].source, map_id(&d, SOURCE));
    assert_eq!(copies[0], copies[1]);
}

#[test]
fn a_source_outside_the_bases_is_refused() {
    let mut d = tides("clean", 0.5);
    run(
        &mut d,
        "node.add",
        json!({ "parent": "/maps", "type": "map", "name": "Elsewhere" }),
    );
    let other = "/maps/map-3";
    for at in [other, VIEW] {
        run(
            &mut d,
            "node.add",
            json!({ "parent": at, "type": "freeform" }),
        );
    }
    let theirs = format!("{other}/freeform");
    let mine = own(&d, "freeform");
    run(&mut d, "coast.add", json!({ "at": SOURCE, "view": VIEW }));
    let (coast, hatch) = (own(&d, "coast"), "/maps/map/hatch");
    let refused = |d: &mut Doc, id: &str, p: Json| assert!(d.run(id, &p).is_err(), "{id} {p}");
    // an unrelated map's layer, and a view's read by the map under it
    for (at, source) in [(coast.as_str(), theirs.as_str()), (COAST, &mine)] {
        refused(&mut d, "coast.link", json!({ "at": at, "source": source }));
    }
    refused(&mut d, "hatch.link", json!({ "at": hatch, "source": mine }));
    for id in ["coast.add", "terrain-edge.add", "hatch.add"] {
        refused(&mut d, id, json!({ "at": theirs, "view": VIEW }));
        refused(&mut d, id, json!({ "at": mine, "view": MAP }));
    }
    run(&mut d, "coast.link", json!({ "at": coast, "source": mine }));
}

// --- a terrain's symbol (disco-12) ----------------------------------------------------------

fn set_symbol(d: &mut Doc, id: &str, to: &str) {
    run(
        d,
        "setting.set-terrain",
        json!({ "at": "/themes/ours", "id": id, "key": "symbol", "value": to }),
    );
}

#[test]
fn any_terrain_takes_a_symbol_and_it_keeps_to_its_own_side_of_the_wall() {
    let (mut d, g, floor, wet) = flooded();
    let [sand, _, sea, pool] = four(&d);
    let _ = pool;
    set_symbol(&mut d, &sea, "none");
    let bare = Derived::of(d.tree());
    assert!(shape(&bare).strays.is_empty(), "still water outside");
    let waves = shape(&bare).marks.clone();
    assert!(!waves.is_empty(), "the pool keeps its waves");
    for symbol in ["stones", "dots", "tufts"] {
        set_symbol(&mut d, &sand, symbol);
        set_symbol(&mut d, &sea, symbol);
        let derived = Derived::of(d.tree());
        let edge = shape(&derived);
        let wall = flatten(&edge.line);
        let own: Vec<_> = edge
            .marks
            .iter()
            .filter(|m| !waves.contains(m))
            .cloned()
            .collect();
        assert_eq!(edge.marks.len() - own.len(), waves.len(), "{symbol}");
        assert!(own.len() > 20, "{symbol}: {}", own.len());
        assert!(edge.strays.len() > 10, "{symbol}: {}", edge.strays.len());
        for p in along(&own) {
            let hex = g.hex_at(p.0, p.1);
            assert!(
                floor.contains(&hex) && !wet.contains(&hex),
                "{symbol}: {p:?}"
            );
            let (inside, off) = against(&wall, p);
            assert!(inside && off > 0.15 * g.size, "{symbol}: {p:?} {off}");
        }
        for p in along(&edge.strays) {
            let (inside, off) = against(&wall, p);
            assert!(!inside && off > BAND * g.size, "{symbol}: {p:?} {off}");
        }
        assert_eq!(edge.marks, shape(&Derived::of(d.tree())).marks, "seeded");
    }
}
