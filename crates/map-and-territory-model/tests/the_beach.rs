//! The first stretch of The Beach (guidance `projects/the-beach/`, epic 40 story 4): a strip map
//! down the side of an A5 page with its key beside it, as a facing pair for low and high tide.
//!
//! It is built through the commands the app runs and saved as
//! `tests/window/fixtures/the-beach.campaign`, its placeholder icons beside it
//! (`the-beach-placeholder-*.svg`). `just fixtures the-beach` writes it again.
//!
//! Low tide is the painted map. High tide is a view of it with a coast of its own over the same
//! painting, one with no flats, so its shore is low tide's high-water line (`high_tide_coast`).

mod common;

use std::path::{Path, PathBuf};

use map_and_territory_model::print::{self, Icons};
use map_and_territory_model::{icon, Derived, MapAndTerritory};
use rhizome_core::IdSource;
use rhizome_pom::{Document, FileStore};
use serde_json::{json, Value as Json};

type Doc = Document<MapAndTerritory>;

const CAMPAIGN: &str = "/campaign/campaign";
/// The sample's colours: blue-black, sand and off-white.
const INK: &str = "#10262e";
const SAND: &str = "#e6c35c";
const PAPER: &str = "#f3f3ee";

/// The setting's five terrains, by the id each keeps from the setting it is copied from.
const SEA: &str = "blood-mires";
const WET: &str = "bone-fields";
const DRY: &str = "ash-thickets";
const CLIFF: &str = "iron-graves";
const TOP: &str = "doom-crags";

/// Flat-top hexes 13.5 mm across: five columns across the strip, A1 to A17 up it.
const RADIUS: f64 = 37.5;

/// For each row from the foot of the strip, how many columns are dry at high water and how many
/// at low water, from the cliff (the sample's `ROWS`).
const TIDES: [(i64, i64); 20] = [
    (2, 4),
    (2, 4),
    (2, 5),
    (1, 4),
    (0, 4),
    (1, 3),
    (1, 4),
    (0, 4),
    (1, 4),
    (2, 5),
    (3, 5),
    (2, 4),
    (1, 4),
    (2, 4),
    (3, 5),
    (2, 4),
    (1, 3),
    (1, 4),
    (2, 4),
    (2, 5),
];

/// The rows where the cliff gives way by a hex.
const CLIFF_BITES: [i64; 3] = [4, 12, 16];

struct Place {
    name: &'static str,
    icon: &'static str,
    column: i64,
    row: i64,
    category: &'static str,
    description: &'static str,
}

const PLACES: [Place; 5] = [
    Place {
        name: "The cliff foot",
        icon: "foot",
        column: 1,
        row: 2,
        category: "landmark",
        description: "Where they wake. There are slide marks down the cliff above, more than the group could have made. The top can’t be reached.",
    },
    Place {
        name: "The waterfall",
        icon: "falls",
        column: 0,
        row: 5,
        category: "landmark",
        description: "Fresh water off the cliff, straight onto the flats, so the tide decides who drinks. Smaller springs come up through the beach further on. Someone has left cups, one for each of the group.",
    },
    Place {
        name: "The caves",
        icon: "caves",
        column: 0,
        row: 8,
        category: "dungeon",
        description: "They flood with the flats. Sleeping places are cut above the high-water line, with tallies beside them. The longest tally stops mid-row.",
    },
    Place {
        name: "Pancake rocks",
        icon: "rocks",
        column: 1,
        row: 11,
        category: "landmark",
        description: "Stacked stone, open at any tide. The blowholes sound one turn before high water. On a long ebb they breathe in.",
    },
    Place {
        name: "The village",
        icon: "village",
        column: 1,
        row: 15,
        category: "settlement",
        description: "Houses on stilts, made of wreckage. These are people who stopped walking. They know the tide to the minute and disagree on the year. Beds are already made for the group, one too few. Ask about the boat, and they say it’s been spoken for.",
    },
];

fn icon_file(name: &str) -> String {
    format!("the-beach-placeholder-{name}.svg")
}

/// The hex in column `column` (0 is A, at the cliff) and row `row` (1 at the foot) as the
/// app's axial hex: the paper's middle is its `(0, 0)`, and A1 is two columns left of it and
/// eight rows down.
fn hex(column: i64, row: i64) -> (i64, i64) {
    let (col, line) = (column - 2, 9 - row);
    (col, line - (col - (col & 1)) / 2)
}

/// Every hex from left of column A to past the sea, and past the strip's ends, with the
/// terrain `of` gives its column and row.
fn cells(of: impl Fn(i64, (i64, i64)) -> Option<&'static str>) -> Vec<Json> {
    let mut out = Vec::new();
    for row in -3..=23 {
        let tides = TIDES[(row.clamp(1, TIDES.len() as i64) - 1) as usize];
        for column in -4..=8 {
            if let Some(terrain) = of(column, tides) {
                let (q, r) = hex(column, row);
                out.push(json!({ "q": q, "r": r, "terrainId": terrain }));
            }
        }
    }
    out
}

fn run(d: &mut Doc, id: &str, p: Json) {
    if let Err(e) = d.run(id, &p) {
        panic!("{id} {p}: {e}");
    }
}

fn set(d: &mut Doc, at: &str, key: &str, value: Json) {
    run(
        d,
        "value.set",
        json!({ "at": at, "key": key, "value": value }),
    );
}

fn rgba(hex: &str) -> Json {
    let c = |i: usize| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.0;
    json!([c(1), c(3), c(5), 1.0])
}

/// The newest layer of `kind` on the map.
fn newest(d: &Doc, map: &str, kind: &str) -> String {
    let n = d.tree().at(map).unwrap();
    let layers = n.order("layers");
    let found = layers.iter().rev().find(|l| l.type_name() == kind);
    found.unwrap().path().to_string()
}

fn layer(d: &mut Doc, map: &str, kind: &str, name: &str) -> String {
    run(
        d,
        "node.add",
        json!({ "parent": map, "type": kind, "name": name }),
    );
    newest(d, map, kind)
}

fn map_at(d: &Doc, index: usize) -> String {
    d.tree().at("/maps").unwrap().order("maps")[index]
        .path()
        .to_string()
}

/// The Beach's own setting: a copy of the document's, renamed and recoloured.
fn setting(d: &mut Doc) {
    run(
        d,
        "setting.make-ours",
        json!({ "at": CAMPAIGN, "name": "The Beach" }),
    );
    let themes = d.tree().at("/themes").unwrap();
    let ours = themes.children().last().unwrap().path().to_string();
    for (id, name, base, colour, description) in [
        (SEA, "Sea", "water", INK, "Deep water, at any tide."),
        (WET, "Wet flats", "forest", SAND, "Sand the tide covers."),
        (DRY, "Sand", "forest", SAND, "Dry at high water."),
        (CLIFF, "Cliff", "hills", PAPER, "Too steep to climb."),
        (TOP, "Cliff top", "mountains", PAPER, "Hidden by cloud."),
    ] {
        for (key, value) in [
            ("name", name),
            ("baseType", base),
            ("description", description),
            // only the sea is dark: the built-in's own marks don't carry over
            ("inkOnDark", if id == SEA { "true" } else { "false" }),
        ] {
            run(
                d,
                "setting.set-terrain",
                json!({ "at": ours, "id": id, "key": key, "value": value }),
            );
        }
        run(
            d,
            "setting.set-colour",
            json!({ "at": ours, "slots": [format!("terrain:{id}")], "colour": rgba(colour) }),
        );
    }
    for (slot, colour) in [
        ("gridLine", INK),
        ("background", PAPER),
        ("ink", "#10262e"),
        ("inkOnDark", "#e6c35c"),
    ] {
        run(
            d,
            "setting.set-colour",
            json!({ "at": ours, "slots": [format!("role:{slot}")], "colour": rgba(colour) }),
        );
    }
}

/// The painted coast: the sea, the flats and the sand with their coast and stipple, then the
/// cliff over them as a coast of its own, so its edge is a smooth line with hachures.
fn coast(d: &mut Doc, m: &str) {
    let tides = layer(d, m, "freeform", "Tides");
    let painted = cells(|column, (high, low)| {
        // the sample draws low water no further out than column D
        let low = low.min(4).max(high + 1);
        Some(if column < high {
            DRY
        } else if column < low {
            WET
        } else {
            SEA
        })
    });
    run(
        d,
        "freeform.paint",
        json!({ "at": tides, "cells": painted }),
    );
    run(d, "coast.add", json!({ "at": tides }));
    let shore = newest(d, m, "coast");
    set(d, &shore, "inside", json!([DRY]));
    set(d, &shore, "flats", json!([WET]));
    set(d, &shore, "sea", json!(SEA));

    run(d, "hatch.add", json!({ "at": tides }));
    let stipple = newest(d, m, "hatch");
    // a fine grain, each hex's own colour moved a step. In the grid's ink the marks would turn
    // light over the sea and rule it with bright lines; the layer has no way to leave water
    // bare, and in its own colour they stay quiet. It offers no dot size of its own either, so
    // closer dots are how they get smaller
    set(d, &stipple, "ink", json!("hex"));
    set(d, &stipple, "inkShade", json!(-0.45));
    set(d, &stipple, "density", json!(1.5));
    set(d, &stipple, "opacity", json!(0.45));
    set(d, &stipple, "variation", json!(0.0));

    let cliff = layer(d, m, "freeform", "Cliff");
    let mut painted = cells(|column, _| match column {
        -1 => Some(CLIFF),
        ..-1 => Some(TOP),
        _ => None,
    });
    // a straight column of hexes draws a straight edge, so it is bitten into here and there:
    // the edge gives way to the left, off the strip, and column A stays whole
    let bites: Vec<(i64, i64)> = CLIFF_BITES.iter().map(|&row| hex(-1, row)).collect();
    painted.retain(|c| !bites.iter().any(|&(q, r)| c["q"] == q && c["r"] == r));
    run(
        d,
        "freeform.paint",
        json!({ "at": cliff, "cells": painted }),
    );
    run(d, "coast.add", json!({ "at": cliff }));
    let edge = newest(d, m, "coast");
    set(d, &edge, "name", json!("Cliff edge"));
    set(d, &edge, "inside", json!([TOP]));
    set(d, &edge, "cliffs", json!(CLIFF));
    set(d, &edge, "sea", json!(""));
    set(d, &edge, "waves", json!("none"));
    set(d, &edge, "looseness", json!(1.0));
}

/// The first stretch's places, with their words from the sample.
fn places(d: &mut Doc, m: &str) {
    let layer = layer(d, m, "locations", "Places");
    set(d, &layer, "marker", json!("none"));
    set(d, &layer, "numbered", json!(false));
    set(d, &layer, "labelStyle", json!("glow"));
    for p in PLACES {
        let (q, r) = hex(p.column, p.row);
        run(
            d,
            "locations.add",
            json!({ "at": layer, "q": q, "r": r, "name": p.name }),
        );
        let n = d.tree().at(&layer).unwrap();
        let at = n.order("locations").last().unwrap().path().to_string();
        set(d, &at, "category", json!(p.category));
        set(d, &at, "description", json!(p.description));
        run(
            d,
            "location.set-icon",
            json!({ "at": at, "file": icon_file(p.icon) }),
        );
    }
}

/// High tide's own coast over low tide's painting, in the view: `coast.add` copies the base's
/// coast there without its flats, so the tide covers them and the stipple stops at the new shore.
fn high_tide_coast(d: &mut Doc, view: &str) {
    let base = map_at(d, 0);
    let tides = d
        .tree()
        .at(&base)
        .unwrap()
        .order("layers")
        .iter()
        .find(|l| l.value("name") == Some(rhizome_core::Value::Text("Tides".into())))
        .unwrap()
        .path()
        .to_string();
    run(d, "coast.add", json!({ "at": tides, "view": view }));
}

/// Builds The Beach in `d`, which is saved where its icons are.
fn build(d: &mut Doc) {
    set(d, CAMPAIGN, "name", json!("The Beach"));
    set(
        d,
        CAMPAIGN,
        "description",
        json!("The first stretch, at low and at high tide. The five icons are placeholders, to be drawn properly."),
    );
    set(d, CAMPAIGN, "bleed", json!(true));
    setting(d);

    run(
        d,
        "node.add",
        json!({ "parent": "/maps", "type": "map", "name": "Low tide" }),
    );
    let m = map_at(d, 0);
    set(d, &m, "layout", json!("map-outer"));
    set(d, &m, "face", json!("serif"));
    set(d, &format!("{m}/paper"), "aspect", json!("18:5"));
    set(d, &format!("{m}/paper"), "orientation", json!("portrait"));
    set(d, &format!("{m}/paper"), "color", rgba(PAPER));
    let grid = format!("{m}/hexgrid");
    set(d, &grid, "orientation", json!("flat"));
    set(d, &grid, "size", json!(RADIUS));
    set(d, &grid, "alpha", json!(0.65));
    set(d, &grid, "coordinates", json!("cells"));
    set(d, &grid, "rowsFrom", json!("bottom"));

    // scratched by hand, so the cliff's edge is ragged and no line is quite true
    set(d, &m, "hand", json!("scratched"));
    coast(d, &m);
    places(d, &m);

    run(d, "map.add-view", json!({ "at": m }));
    let view = map_at(d, 1);
    set(d, &view, "name", json!("High tide"));
    high_tide_coast(d, &view);
}

fn fixtures() -> PathBuf {
    common::fixture("the-beach").parent().unwrap().to_path_buf()
}

fn saved_text() -> String {
    let dir = std::env::temp_dir().join(format!("the-beach-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for p in PLACES {
        let file = icon_file(p.icon);
        std::fs::copy(fixtures().join(&file), dir.join(&file)).unwrap();
    }
    let mut d: Doc = Document::new_with_ids(FileStore, IdSource::sequential()).unwrap();
    let path = dir.join("the-beach.campaign");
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
    common::check_or_write("the-beach", &text);
}

fn open() -> Doc {
    let (d, _): (Doc, _) = Document::open(FileStore, common::fixture("the-beach")).unwrap();
    d
}

#[test]
fn the_fixture_opens() {
    let d = open();
    assert!(!d.is_unsaved());
    assert_eq!(d.tree().at("/maps").unwrap().children().count(), 2);
}

/// Each tide is one page: the strip down the outer side, off the page's top, bottom and side,
/// and the key beside it, none of it running over.
#[test]
fn each_tide_is_one_page_with_its_key_beside_the_strip() {
    let d = open();
    let icons: Icons = PLACES
        .iter()
        .map(|p| {
            let file = icon_file(p.icon);
            let mask = icon::mask_file(&fixtures().join(&file)).unwrap();
            (file, mask)
        })
        .collect();
    let mm = |points: f64| points / 72.0 * 25.4;
    // high tide on the left (even) page, low tide on the right
    for (index, number) in [(1, 2), (0, 3)] {
        let s = print::sheet_with(&d, &map_at(&d, index), &icons, number).unwrap();
        assert_eq!(s.pages(), 1);
        assert_eq!(s.key.len(), 1);
        assert!(s.key[0].on_map_page);
        assert!(s.bled);
        assert!((mm(s.bleed) - 3.0).abs() < 0.01);
        // A5 upright
        assert!((mm(s.page.0) - 148.0).abs() < 0.1 && (mm(s.page.1) - 210.0).abs() < 0.1);
        // the strip is 60 by 216 mm: the page's height and the bleed, off the outer side
        assert!((mm(s.map.w) - 60.0).abs() < 0.1, "{}", mm(s.map.w));
        assert!((mm(s.map.h) - 216.0).abs() < 0.1, "{}", mm(s.map.h));
        assert!((mm(s.map.y) + 3.0).abs() < 0.1);
        let left = if number % 2 == 0 {
            -3.0
        } else {
            148.0 + 3.0 - 60.0
        };
        assert!((mm(s.map.x) - left).abs() < 0.1, "{}", mm(s.map.x));

        // the key: every place by its hex, its words whole, on the page and clear of the strip
        let runs = &s.key[0].runs;
        let text: String = runs
            .iter()
            .map(|r| r.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        for name in ["B2", "A5", "A8", "B11", "B15"] {
            assert!(text.contains(name), "{name}: {text}");
        }
        assert!(text.contains("spoken for."));
        assert_eq!(s.key[0].icons.len(), PLACES.len());
        for r in runs {
            assert!(r.y < s.page.1, "{}", r.text);
            if number % 2 == 0 {
                assert!(r.x > s.map.x + s.map.w, "{}", r.text);
            } else {
                assert!(r.x < s.map.x, "{}", r.text);
            }
        }
    }
}

/// High tide's coast is the view's own: no flats, and its shore is where low tide's high water
/// runs. Low tide keeps its flats.
#[test]
fn the_high_tide_coast_is_low_tides_high_water() {
    let d = open();
    let derived = Derived::of(d.tree());
    let view = d.tree().at(map_at(&d, 1)).unwrap().id().to_string();
    let high = &derived.view_coast[&view];

    // the tides' coast is the one with water waves; the cliff's has none
    let low: Vec<_> = derived
        .coast
        .values()
        .filter(|c| !c.ripples.is_empty())
        .collect();
    assert_eq!(low.len(), 1);
    assert!(!low[0].flats.q.is_empty() && !low[0].flats.path.is_empty());

    let own: Vec<_> = high
        .iter()
        .filter(|(layer, _)| !derived.coast.contains_key(*layer))
        .map(|(_, c)| c)
        .collect();
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].source, low[0].source);
    assert!(own[0].flats.q.is_empty() && own[0].flats.path.is_empty());
    assert_eq!(own[0].line, low[0].land.path);
    assert_eq!(own[0].land.path, own[0].line);
    assert_ne!(own[0].line, low[0].line);
    // the cliff is drawn on both, and nothing else
    assert_eq!(derived.coast.len(), 2);
    assert_eq!(high.len(), 2);
}

/// Both tides' keys list the same places by the same coordinates, in the same order.
#[test]
fn both_tides_key_the_same_places() {
    let d = open();
    let [low, high] = [0, 1].map(|index| {
        let s = print::sheet_with(&d, &map_at(&d, index), &Icons::new(), 1).unwrap();
        s.key[0]
            .runs
            .iter()
            .map(|r| r.text.clone())
            .filter(|t| !t.starts_with("Key to"))
            .collect::<Vec<_>>()
    });
    assert_eq!(low, high);
    let at = |name: &str| low.iter().position(|t| t == name).expect(name);
    let order: Vec<usize> = PLACES.iter().rev().map(|p| at(p.name)).collect();
    assert!(order.is_sorted(), "{low:?}");
}

/// The campaign names its icons relative to itself, so the two travel together.
#[test]
fn the_icons_are_beside_the_fixture() {
    let text = std::fs::read_to_string(common::fixture("the-beach")).unwrap();
    for p in PLACES {
        let file = icon_file(p.icon);
        assert!(text.contains(&file));
        assert!(Path::new(&fixtures().join(&file)).is_file());
    }
}
