//! The Beach's lighthouse page (guidance `projects/the-beach/`, epic 41 story 4): four floors
//! painted as hexes up one tall map, their walls drawn round them, furniture as place icons in
//! a layer out of the key, and the four floors keyed beside the map.
//!
//! It is built through the commands the app runs and saved as
//! `tests/window/fixtures/the-lighthouse.campaign`, its icons beside it
//! (`the-lighthouse-*.svg`). `just fixtures the-lighthouse` writes it again. The words are a
//! draft.

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use common::{layer, map_at, newest, rgba, run, set, Doc, Terrain, CAMPAIGN, INK, PAPER};
use map_and_territory_model::print::{self, Icons};
use map_and_territory_model::{icon, locations};
use rhizome_core::IdSource;
use rhizome_pom::{Document, FileStore};
use serde_json::{json, Value as Json};

/// The setting's three terrains, by the id each keeps from the setting it is copied from.
const FLOOR: &str = "ash-thickets";
const FLOODED: &str = "bone-fields";
const SEA: &str = "blood-mires";

/// Flat-top hexes 6.2 mm across the flats.
const RADIUS: f64 = 20.0;
/// The paper of a strip map, in paper px.
const PAPER_SIZE: (f64, f64) = (1200.0 / 3.6, 1200.0);

/// Each floor's middle and half sizes in paper px, the lamp first.
const FLOORS: [(f64, f64, f64, f64); 4] = [
    (175.0, 160.0, 108.0, 96.0),
    (172.0, 444.0, 108.0, 102.0),
    (172.0, 736.0, 108.0, 100.0),
    (173.0, 1032.0, 106.0, 100.0),
];

/// The door: one hex painted out through the third floor's east wall.
const DOOR: (f64, f64) = (288.0, 738.0);

/// A piece of furniture: its icon, where it stands in paper px, and its long side against a
/// 36 px icon.
type Piece = (&'static str, (f64, f64), f64);

/// Doors, stairs and furniture, floor by floor; a later one covers an earlier one.
const FURNITURE: [Piece; 21] = [
    // the lamp
    ("lamp", (167.0, 176.0), 1.6),
    ("stairs-down", (117.0, 160.0), 1.6),
    // the keeper's room
    ("stairs-up", (107.0, 409.0), 1.3),
    ("stairs-down", (107.0, 461.0), 1.3),
    ("table", (167.0, 409.0), 1.6),
    ("chair", (167.0, 444.0), 0.6),
    ("bed", (227.0, 443.0), 1.75),
    ("stove", (167.0, 513.0), 0.9),
    // the door
    ("stairs-up", (137.0, 687.0), 1.2),
    ("stairs-down", (107.0, 739.0), 1.6),
    ("hatch", (137.0, 722.0), 0.95),
    ("wardrobe-tipped", (197.0, 690.0), 2.15),
    ("wardrobe", (227.0, 722.0), 2.15),
    ("chair-tipped", (167.0, 670.0), 0.8),
    ("chair-tipped", (197.0, 739.0), 0.8),
    ("bed-tipped", (227.0, 774.0), 1.65),
    ("chair-tipped", (167.0, 756.0), 0.8),
    ("door", DOOR, 1.15),
    // below the door
    ("stairs-up", (137.0, 999.0), 1.6),
    ("stairs-down", (167.0, 1069.0), 1.6),
    ("stairs-down", (137.0, 1051.0), 1.2),
];

/// A floor as the key has it: its name, where its number stands and its words.
struct Floor {
    name: &'static str,
    at: (f64, f64),
    description: &'static str,
}

const KEYED: [Floor; 4] = [
    Floor {
        name: "The lamp",
        at: (87.0, 87.0),
        description: "It shines back along the beach, not out to sea. From up here you can see the group’s own tracks, and a second set beside them.",
    },
    Floor {
        name: "The keeper’s room",
        at: (87.0, 330.0),
        description: "The keeper has been expecting the group. The log has their names, spelled wrong, with tomorrow’s date.",
    },
    Floor {
        name: "The door",
        at: (87.0, 635.0),
        description: "Barricaded from the inside, with furniture that is too big for the stairs.",
    },
    Floor {
        name: "Below the door",
        at: (87.0, 947.0),
        description: "The stairs go on down. The sea fills this floor, and it drains only on a long ebb.",
    },
];

fn icon_names() -> BTreeSet<&'static str> {
    FURNITURE.iter().map(|p| p.0).collect()
}

fn icon_file(name: &str) -> String {
    format!("the-lighthouse-{name}.svg")
}

/// The middle of the flat-top hex `(q, r)` in paper px: the paper's middle is `(0, 0)`.
fn centre(q: i64, r: i64) -> (f64, f64) {
    let (w, h) = PAPER_SIZE;
    (
        w / 2.0 + 1.5 * RADIUS * q as f64,
        h / 2.0 + 3f64.sqrt() * RADIUS * (r as f64 + q as f64 / 2.0),
    )
}

/// The hex whose middle is nearest `(x, y)`.
fn hex_at((x, y): (f64, f64)) -> (i64, i64) {
    let far = |&(q, r): &(i64, i64)| {
        let c = centre(q, r);
        (c.0 - x).hypot(c.1 - y)
    };
    (-8..=8)
        .flat_map(|q| (-30..=30).map(move |r| (q, r)))
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .unwrap()
}

/// Every hex of the paper: a floor where it falls in one, ragged as a brush leaves it, the
/// lowest flooded, and the sea everywhere else.
fn cells() -> Vec<Json> {
    let (w, h) = PAPER_SIZE;
    let door = hex_at(DOOR);
    let mut out = Vec::new();
    for q in -7..=7 {
        for r in -28..=28 {
            let (x, y) = centre(q, r);
            if !(-RADIUS..w + RADIUS).contains(&x) || !(-RADIUS..h + RADIUS).contains(&y) {
                continue;
            }
            let ragged =
                ((q * 7919 + r * 104_729) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56;
            let reach = 0.9 + 0.24 * ragged as f64 / 255.0;
            let floor = FLOORS.iter().position(|&(cx, cy, a, b)| {
                ((x - cx) / a).powi(2) + ((y - cy) / b).powi(2) < reach
            });
            let terrain = match floor {
                _ if (q, r) == door => FLOOR,
                Some(3) => FLOODED,
                Some(_) => FLOOR,
                None => SEA,
            };
            out.push(json!({ "q": q, "r": r, "terrainId": terrain }));
        }
    }
    out
}

fn setting(d: &mut Doc) {
    let terrain = |id, name, base, colour, description, dark| Terrain {
        id,
        name,
        base,
        colour,
        description,
        dark,
    };
    common::own_setting(
        d,
        "The lighthouse",
        &[
            terrain(FLOOR, "Floor", "plains", PAPER, "Inside the walls.", false),
            terrain(
                FLOODED,
                "Flooded floor",
                "water",
                INK,
                "Under the sea.",
                true,
            ),
            terrain(SEA, "Sea", "water", INK, "Round the tower.", true),
        ],
    );
}

/// The newest place of the locations layer at `layer`.
fn place(d: &mut Doc, layer: &str, (q, r): (i64, i64), name: &str) -> String {
    run(
        d,
        "locations.add",
        json!({ "at": layer, "q": q, "r": r, "name": name }),
    );
    let n = d.tree().at(layer).unwrap();
    n.order("locations").last().unwrap().path().to_string()
}

fn furniture(d: &mut Doc, m: &str) {
    let layer = layer(d, m, "locations", "Furniture");
    set(d, &layer, "listed", json!(false));
    set(d, &layer, "showLabels", json!(false));
    set(d, &layer, "marker", json!("none"));
    set(d, &layer, "size", json!(2.0));
    for (name, at, size) in FURNITURE {
        let called = name.trim_end_matches("-tipped").replace('-', " ");
        let at = place(d, &layer, hex_at(at), &called);
        set(d, &at, "size", json!(size));
        run(
            d,
            "location.set-icon",
            json!({ "at": at, "file": icon_file(name) }),
        );
    }
}

/// The four floors, numbered from the top so their words run in the picture's order.
fn floors(d: &mut Doc, m: &str) {
    let layer = layer(d, m, "locations", "Floors");
    set(d, &layer, "showLabels", json!(false));
    set(d, &layer, "size", json!(1.8));
    for f in KEYED {
        let at = place(d, &layer, hex_at(f.at), f.name);
        set(d, &at, "description", json!(f.description));
    }
}

/// Builds the lighthouse in `d`, which is saved where its icons are.
fn build(d: &mut Doc) {
    set(d, CAMPAIGN, "name", json!("The lighthouse"));
    set(
        d,
        CAMPAIGN,
        "description",
        json!("The lighthouse in four floors. A draft: the words are to be rewritten."),
    );
    set(d, CAMPAIGN, "bleed", json!(true));
    setting(d);

    run(
        d,
        "node.add",
        json!({ "parent": "/maps", "type": "map", "name": "the lighthouse" }),
    );
    let m = map_at(d, 0);
    // the strip on the left of a page exported alone, which is a right page
    set(d, &m, "layout", json!("map-inner"));
    set(d, &m, "hand", json!("drawn"));
    set(d, &format!("{m}/paper"), "aspect", json!("18:5"));
    set(d, &format!("{m}/paper"), "orientation", json!("portrait"));
    set(d, &format!("{m}/paper"), "color", rgba(PAPER));
    let grid = format!("{m}/hexgrid");
    set(d, &grid, "orientation", json!("flat"));
    set(d, &grid, "size", json!(RADIUS));
    set(d, &grid, "alpha", json!(0.45));
    set(d, &grid, "coordinates", json!("cells"));

    let rooms = layer(d, &m, "freeform", "Floors and sea");
    run(
        d,
        "freeform.paint",
        json!({ "at": rooms, "cells": cells() }),
    );
    run(d, "terrain-edge.add", json!({ "at": rooms }));
    let walls = newest(d, &m, "terrain-edge");
    set(d, &walls, "name", json!("Walls"));
    set(d, &walls, "inside", json!([FLOOR, FLOODED]));

    furniture(d, &m);
    floors(d, &m);
}

fn fixtures() -> PathBuf {
    common::fixture("the-lighthouse")
        .parent()
        .unwrap()
        .to_path_buf()
}

fn saved_text() -> String {
    let dir = std::env::temp_dir().join(format!("the-lighthouse-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in icon_names() {
        let file = icon_file(name);
        std::fs::copy(fixtures().join(&file), dir.join(&file)).unwrap();
    }
    let mut d: Doc = Document::new_with_ids(FileStore, IdSource::sequential()).unwrap();
    let path = dir.join("the-lighthouse.campaign");
    // saved first: an icon's path is read against the campaign's folder
    d.save_as(&path).unwrap();
    build(&mut d);
    d.save().unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    text
}

#[test]
fn the_fixture_is_current() {
    let text = saved_text();
    common::check_or_write("the-lighthouse", &text);
}

fn open() -> Doc {
    let (d, _): (Doc, _) = Document::open(FileStore, common::fixture("the-lighthouse")).unwrap();
    d
}

/// One tall map whose key holds the four floors and none of the furniture, all on one page.
#[test]
fn the_key_has_the_four_floors_on_one_page() {
    let d = open();
    assert!(!d.is_unsaved());
    assert_eq!(d.tree().at("/maps").unwrap().children().count(), 1);
    let m = map_at(&d, 0);
    let key = locations::key(&d, &m).unwrap();
    let listed: Vec<(Option<u32>, &str)> = key
        .entries
        .iter()
        .map(|e| (e.number, e.name.as_str()))
        .collect();
    let want: Vec<(Option<u32>, &str)> = KEYED
        .iter()
        .zip(1..)
        .map(|(f, n)| (Some(n), f.name))
        .collect();
    assert_eq!(listed, want);

    let s = print::sheet_with(&d, &m, &Icons::new(), 1).unwrap();
    assert_eq!(s.pages(), 1);
    assert!(s.bled && s.key[0].on_map_page);
}

/// The hexes are named in one run down the map, so a floor lower on the page has higher rows.
#[test]
fn one_run_of_rows_names_all_four_floors() {
    let d = open();
    let key = locations::key(&d, &map_at(&d, 0)).unwrap();
    let rows: Vec<u32> = key
        .entries
        .iter()
        .map(|e| {
            let at = e.at.as_deref().unwrap();
            at.trim_start_matches(char::is_alphabetic).parse().unwrap()
        })
        .collect();
    assert!(rows.windows(2).all(|w| w[0] < w[1]), "{rows:?}");
}

/// Every icon is beside the fixture, named by the campaign, and one an icon can be.
#[test]
fn the_icons_are_beside_the_fixture() {
    let text = std::fs::read_to_string(common::fixture("the-lighthouse")).unwrap();
    for name in icon_names() {
        let file = icon_file(name);
        assert!(text.contains(&file), "{file}");
        icon::mask_file(&fixtures().join(&file)).unwrap();
    }
}
