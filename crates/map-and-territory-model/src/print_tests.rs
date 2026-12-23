//! The page layout: the map's place, the key's lines, and what the document says about both.

use rhizome_core::IdSource;
use rhizome_pom::{Document, MemoryStore};
use serde_json::json;

use super::icon::Mask;
use super::kinds::{ASPECTS, MAP_LAYOUTS};
use super::locations::{Key, KeyEntry};
use super::print::{
    contrast, lay_out, lay_out_with, mm_to_pt, paper_of, paper_size, paper_trim, sheet, sheet_with,
    text_width, wrap, Cut, IconAt, Icons, Inks, MapLayout, PageSize, PageSpec, Rect, Shape, Sheet,
};
use super::{MapAndTerritory, CAMPAIGN};

type Doc = Document<MapAndTerritory>;

fn page(size: PageSize, landscape: bool, margin_mm: f64) -> PageSpec {
    PageSpec {
        size,
        landscape,
        margin_mm,
        bleed: false,
    }
}

fn a4(margin_mm: f64) -> PageSpec {
    page(PageSize::A4, false, margin_mm)
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}

/// The map's rectangle in mm.
fn map_mm(s: &Sheet) -> [f64; 4] {
    let mm = |pt: f64| pt / mm_to_pt(1.0);
    [mm(s.map.x), mm(s.map.y), mm(s.map.w), mm(s.map.h)]
}

fn place(n: u32, name: &str, hidden: bool) -> KeyEntry {
    KeyEntry {
        number: Some(n),
        name: name.into(),
        category: "Landmark".into(),
        at: None,
        description: "Held by the Vane since the flood (they say).".into(),
        icon: None,
        hidden,
    }
}

fn key_of(n: u32) -> Key {
    Key {
        map: "Fen".into(),
        entries: (1..=n)
            .map(|n| place(n, &format!("Place {n}"), false))
            .collect(),
    }
}

#[test]
fn sizes_a4_and_a5_and_swaps_for_landscape() {
    let s = lay_out(a4(10.0), 1.0, MapLayout::default(), None);
    near(s.page.0, mm_to_pt(210.0));
    near(s.page.1, mm_to_pt(297.0));
    assert_eq!(page(PageSize::A5, false, 10.0).page_mm(), (148.0, 210.0));
    assert_eq!(page(PageSize::A5, true, 10.0).page_mm(), (210.0, 148.0));
    near(mm_to_pt(25.4), 72.0);
    assert!((mm_to_pt(210.0) - 595.28).abs() < 0.01);
}

#[test]
fn a_wide_map_is_full_width_inside_the_margins_at_the_top() {
    let s = lay_out(a4(10.0), 16.0 / 10.0, MapLayout::Top(1), None);
    let [x, y, w, h] = map_mm(&s);
    near(x, 10.0);
    near(y, 10.0);
    near(w, 190.0);
    near(h, 118.75);
}

#[test]
fn bottom_alone_and_the_columns_place_the_map_by_their_layout() {
    let at = |layout| map_mm(&lay_out(a4(10.0), 16.0 / 9.0, layout, None));
    let h = 190.0 / (16.0 / 9.0);
    near(at(MapLayout::Top(1))[1], 10.0);
    near(at(MapLayout::Top(2))[1], 10.0);
    near(at(MapLayout::Top(3))[1], 10.0);
    near(at(MapLayout::Bottom)[1], 297.0 - 10.0 - h);
    near(at(MapLayout::Alone)[1], (297.0 - h) / 2.0);
    // the shape is the map's whatever the layout
    near(at(MapLayout::Bottom)[3], h);
}

#[test]
fn every_paper_aspect_stays_on_the_page_and_keeps_its_shape() {
    for size in [PageSize::A5, PageSize::A4] {
        for landscape in [false, true] {
            for aspect in [1.0, 4.0 / 3.0, 1.6, 0.625, 0.25] {
                let p = page(size, landscape, 10.0);
                let s = lay_out(p, aspect, MapLayout::Top(1), None);
                let [x, y, w, h] = map_mm(&s);
                let (pw, ph) = p.page_mm();
                assert!(x >= -1e-9 && y >= -1e-9);
                assert!(x + w <= pw + 1e-9 && y + h <= ph + 1e-9);
                near(w / h, aspect);
                let (rw, rh) = s.map_px;
                assert!(f64::from(rw) <= (pw / 25.4 * 300.0).ceil());
                assert!(f64::from(rh) <= (ph / 25.4 * 300.0).ceil());
            }
        }
    }
}

#[test]
fn a_map_too_tall_for_the_width_fits_the_height_and_is_centred_across() {
    let s = lay_out(page(PageSize::A4, true, 10.0), 1.0, MapLayout::Top(1), None);
    let [x, y, w, h] = map_mm(&s);
    near(h, 190.0);
    near(w, 190.0);
    near(y, 10.0);
    near(x, 10.0 + (277.0 - 190.0) / 2.0);
    near(x + w / 2.0, 297.0 / 2.0);
    // a very tall map on A5
    let s = lay_out(
        page(PageSize::A5, false, 10.0),
        0.25,
        MapLayout::Top(1),
        None,
    );
    let [x, _, w, h] = map_mm(&s);
    near(h, 190.0);
    near(w, 47.5);
    near(x + w / 2.0, 74.0);
}

#[test]
fn zero_margin_fills_the_page_when_the_aspect_matches() {
    let s = lay_out(a4(0.0), 210.0 / 297.0, MapLayout::Top(1), None);
    assert_eq!(map_mm(&s).map(f64::round), [0.0, 0.0, 210.0, 297.0]);
    assert_eq!(s.map_px, (2480, 3508));
    let s = lay_out(a4(0.0), 1.0, MapLayout::Top(1), None);
    assert_eq!(map_mm(&s).map(f64::round), [0.0, 0.0, 210.0, 210.0]);
}

#[test]
fn pixel_edges_are_rounded_and_the_size_is_their_difference() {
    // A5, 10 mm margin, square: 10 mm is 118.11 px, 138 mm is 1629.92 px
    let s = lay_out(
        page(PageSize::A5, false, 10.0),
        1.0,
        MapLayout::Top(1),
        None,
    );
    assert_eq!(s.map_px, (1630 - 118, 1630 - 118));
}

#[test]
fn a_margin_larger_than_the_page_leaves_a_zero_map_inside_it() {
    let s = lay_out(
        page(PageSize::A5, false, 500.0),
        1.6,
        MapLayout::Top(1),
        None,
    );
    assert_eq!(s.map.w, 0.0);
    assert_eq!(s.map.h, 0.0);
    assert_eq!(s.map_px, (0, 0));
    assert!(s.map.x <= s.page.0);
    let s = lay_out(
        page(PageSize::A5, false, -5.0),
        1.0,
        MapLayout::Top(1),
        None,
    );
    near(map_mm(&s)[0], 0.0);
}

#[test]
fn the_key_runs_from_the_page_margin_not_from_the_maps_left_edge() {
    // landscape A4, a square map: it fits the height and sits 43.5 mm in from the margin
    let p = page(PageSize::A4, true, 10.0);
    let key = key_of(3);
    let s = lay_out(p, 1.0, MapLayout::Top(1), Some(&key));
    assert!(map_mm(&s)[0] > 40.0);
    // the map fills the height, so the key is on pages of its own
    assert!(!s.key[0].on_map_page);
    let margin = mm_to_pt(10.0);
    let title = &s.key[0].runs[0];
    assert_eq!(title.text, "Key to Fen");
    near(title.x, margin);
    for run in s.key.iter().flat_map(|p| &p.runs) {
        assert!(run.x >= margin - 1e-9, "{run:?}");
    }
    near(title.y, margin + 16.0);
}

#[test]
fn a_small_margin_is_kept_not_raised_to_a_floor() {
    let key = key_of(3);
    let s = lay_out(a4(2.0), 1.6, MapLayout::Top(1), Some(&key));
    let first = &s.key[0];
    assert!(first.on_map_page);
    near(first.runs[0].x, mm_to_pt(2.0));
    // the numbers sit at the margin too
    let one = first.runs.iter().find(|r| r.text == "1").unwrap();
    near(one.x, mm_to_pt(2.0));
}

#[test]
fn map_top_sets_the_key_under_the_map_on_the_maps_page() {
    let key = key_of(3);
    let s = lay_out(a4(10.0), 1.6, MapLayout::Top(1), Some(&key));
    assert_eq!(s.key.len(), 1);
    assert!(s.key[0].on_map_page);
    let map_bottom = s.map.y + s.map.h;
    for run in &s.key[0].runs {
        assert!(run.y > map_bottom + 14.0, "{run:?}");
        assert!(run.y <= s.page.1 - mm_to_pt(10.0) + 1e-9, "{run:?}");
    }
}

#[test]
fn a_map_that_fills_the_page_leaves_the_key_pages_of_its_own() {
    let key = key_of(3);
    let s = lay_out(a4(10.0), 190.0 / 277.0, MapLayout::Top(1), Some(&key));
    assert_eq!(s.key.len(), 1);
    assert!(!s.key[0].on_map_page);
}

#[test]
fn the_columns_fill_each_before_the_next() {
    let key = key_of(30);
    let s = lay_out(a4(10.0), 1.6, MapLayout::Top(3), Some(&key));
    let x_of = |name: &str| {
        s.key
            .iter()
            .flat_map(|p| &p.runs)
            .find(|r| r.text == name)
            .unwrap_or_else(|| panic!("{name}"))
            .x
    };
    let mut cols: Vec<f64> = (1..=30).map(|n| x_of(&format!("Place {n}"))).collect();
    cols.dedup();
    assert!(cols.len() >= 3, "{cols:?}");
    // never back to an earlier column within a page
    assert!(cols[0] < cols[1] && cols[1] < cols[2]);
    // the three columns sit between the margins
    let margin = mm_to_pt(10.0);
    assert!(cols.iter().all(|&x| x >= margin));
}

#[test]
fn bottom_sets_the_key_above_the_map() {
    let key = key_of(3);
    let s = lay_out(a4(10.0), 1.6, MapLayout::Bottom, Some(&key));
    assert_eq!(s.key.len(), 1);
    assert!(s.key[0].on_map_page);
    let top = mm_to_pt(10.0);
    for run in &s.key[0].runs {
        assert!(run.y > top && run.y < s.map.y - 14.0 + 1e-9, "{run:?}");
    }
}

#[test]
fn alone_puts_the_whole_key_after_the_map() {
    let s = lay_out(a4(10.0), 1.6, MapLayout::Alone, Some(&key_of(3)));
    assert_eq!(s.key.len(), 1);
    assert!(!s.key[0].on_map_page);
}

#[test]
fn a_long_key_runs_on_to_more_pages_in_order() {
    let mut key = key_of(60);
    for e in &mut key.entries {
        e.description = "A long line about what waits there, ".repeat(4);
    }
    let s = lay_out(a4(10.0), 1.6, MapLayout::Alone, Some(&key));
    assert!(s.key.len() > 2, "{} pages", s.key.len());
    assert!(s.key.iter().skip(1).all(|p| !p.on_map_page));
    let names: Vec<&str> = s
        .key
        .iter()
        .flat_map(|p| &p.runs)
        .filter(|r| r.text.starts_with("Place "))
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(names.len(), 60);
    assert_eq!(names[0], "Place 1");
    assert_eq!(names[59], "Place 60");
    // every run is inside the page's margins
    let (pw, ph) = s.page;
    let m = mm_to_pt(10.0);
    for r in s.key.iter().flat_map(|p| &p.runs) {
        assert!(r.x >= m - 1e-9 && r.x < pw - m, "{r:?}");
        assert!(r.y <= ph - m + 1e-9, "{r:?}");
    }
}

#[test]
fn hidden_places_and_an_empty_key_print_nothing() {
    let mut key = key_of(2);
    key.entries[1].hidden = true;
    let s = lay_out(a4(10.0), 1.6, MapLayout::Alone, Some(&key));
    let texts: Vec<&str> = s.key[0].runs.iter().map(|r| r.text.as_str()).collect();
    assert!(texts.contains(&"Place 1"));
    assert!(!texts.contains(&"Place 2"));
    key.entries.clear();
    assert!(lay_out(a4(10.0), 1.6, MapLayout::Alone, Some(&key))
        .key
        .is_empty());
    assert!(lay_out(a4(10.0), 1.6, MapLayout::Alone, None)
        .key
        .is_empty());
}

#[test]
fn a_category_is_grey_after_the_name_and_a_number_and_name_are_bold() {
    let s = lay_out(a4(10.0), 1.6, MapLayout::Alone, Some(&key_of(1)));
    let runs = &s.key[0].runs;
    let get = |t: &str| runs.iter().find(|r| r.text == t).unwrap();
    assert!(get("1").bold && get("Place 1").bold);
    assert!(get("Landmark").grey && !get("Landmark").bold);
    assert!(get("Landmark").x > get("Place 1").x);
    near(get("Landmark").y, get("Place 1").y);
}

#[test]
fn wrapping_breaks_at_spaces_within_the_width() {
    let lines = wrap("one two three four", 10.0, 40.0);
    assert_eq!(lines, ["one two", "three", "four"]);
    assert!(lines.iter().all(|l| text_width(l, 10.0) <= 40.0));
}

#[test]
fn layout_names_parse_and_unknown_ones_do_not() {
    assert_eq!(MapLayout::parse("key-after"), Some(MapLayout::Alone));
    assert_eq!(MapLayout::parse("map-top-3col"), Some(MapLayout::Top(3)));
    assert_eq!(MapLayout::parse("anything"), None);
    assert_eq!(MapLayout::parse(""), None);
    assert_eq!(MapLayout::default(), MapLayout::Top(1));
}

#[test]
fn the_layout_name_list_and_the_enum_agree() {
    for name in MAP_LAYOUTS {
        let layout = MapLayout::parse(name).unwrap_or_else(|| panic!("{name} doesn't parse"));
        assert_eq!(layout.name(), *name);
    }
    for layout in [
        MapLayout::Top(1),
        MapLayout::Top(2),
        MapLayout::Top(3),
        MapLayout::Bottom,
        MapLayout::Alone,
        MapLayout::Outer,
        MapLayout::Inner,
        MapLayout::Band,
    ] {
        assert!(MAP_LAYOUTS.contains(&layout.name()), "{}", layout.name());
    }
    assert_eq!(MAP_LAYOUTS.len(), 8);
}

// ---- icons (epic 39) ----

fn mask_of(width: u32, height: u32) -> Mask {
    Mask {
        width,
        height,
        alpha: vec![255; (width * height) as usize],
    }
}

/// Three places, the second with the icon `light.svg`.
fn lit_key() -> Key {
    let mut key = key_of(3);
    key.entries[1].icon = Some("light.svg".into());
    key
}

fn icons_of(mask: Mask) -> Icons {
    Icons::from([("light.svg".to_string(), mask)])
}

/// The one icon's rectangle, and the baseline of its place's name.
fn placed_icon(mask: Mask) -> (Rect, f64) {
    let s = lay_out_with(
        a4(10.0),
        1.6,
        MapLayout::Alone,
        Some(&lit_key()),
        &icons_of(mask),
    );
    let [IconAt { icon: 0, rect }] = s.key[0].icons[..] else {
        panic!("{:?}", s.key[0].icons)
    };
    let name = s.key[0].runs.iter().find(|r| r.text == "Place 2").unwrap();
    (rect, name.y)
}

#[test]
fn an_icon_stands_where_its_places_number_would_and_the_rest_is_unmoved() {
    let plain = lay_out(a4(10.0), 1.6, MapLayout::Alone, Some(&lit_key()));
    let lit = lay_out_with(
        a4(10.0),
        1.6,
        MapLayout::Alone,
        Some(&lit_key()),
        &icons_of(mask_of(512, 512)),
    );
    // the same lines in the same places, less the one number; the numbering doesn't change
    let mut want = plain.key[0].runs.clone();
    want.retain(|r| r.text != "2");
    assert_eq!(lit.key[0].runs, want);
    assert!(lit.key[0].runs.iter().any(|r| r.text == "3"));
    assert_eq!(lit.icons, [mask_of(512, 512)]);
    let (rect, baseline) = placed_icon(mask_of(512, 512));
    near(rect.x, mm_to_pt(10.0));
    near(rect.w, rect.h);
    // centred on the name's capitals (0.72 of 11 pt), and inside its line
    near(rect.y + rect.h / 2.0, baseline - 11.0 * 0.72 / 2.0);
    assert!(rect.y >= baseline - 11.0 && rect.y + rect.h <= baseline + 11.0 * 0.25 + 1e-9);
}

#[test]
fn wide_and_tall_icons_keep_their_shape_inside_the_numbers_column() {
    let indent = text_width("000 ", 11.0);
    let (square, _) = placed_icon(mask_of(512, 512));
    let (wide, baseline) = placed_icon(mask_of(512, 128));
    let (tall, _) = placed_icon(mask_of(128, 512));
    near(wide.w, indent - 4.0);
    near(wide.w / wide.h, 4.0);
    near(tall.h, square.h);
    near(tall.h / tall.w, 4.0);
    for r in [square, wide, tall] {
        near(r.x, mm_to_pt(10.0));
        near(r.y + r.h / 2.0, baseline - 11.0 * 0.72 / 2.0);
        assert!(r.w <= indent - 4.0 + 1e-9 && r.h <= square.h + 1e-9);
    }
}

#[test]
fn places_sharing_a_picture_share_one_mask_and_a_hidden_place_draws_none() {
    let mut key = key_of(3);
    for (e, file) in key
        .entries
        .iter_mut()
        .zip(["a.svg", "copy-of-a.png", "a.svg"])
    {
        e.icon = Some(file.into());
    }
    key.entries[2].hidden = true;
    let icons = Icons::from([
        ("a.svg".to_string(), mask_of(2, 2)),
        ("copy-of-a.png".to_string(), mask_of(2, 2)),
    ]);
    let s = lay_out_with(a4(10.0), 1.6, MapLayout::Alone, Some(&key), &icons);
    assert_eq!(s.icons.len(), 1);
    assert_eq!(s.key[0].icons.len(), 2);
}

#[test]
fn an_icon_goes_to_the_column_and_page_of_its_name() {
    let mut key = key_of(90);
    for e in &mut key.entries {
        e.icon = Some("light.svg".into());
        e.description = "A long line about what waits there, ".repeat(3);
    }
    let s = lay_out_with(
        a4(10.0),
        1.6,
        MapLayout::Top(3),
        Some(&key),
        &icons_of(mask_of(128, 512)),
    );
    assert!(s.key.len() > 1);
    for page in &s.key {
        let names: Vec<_> = page
            .runs
            .iter()
            .filter(|r| r.text.starts_with("Place "))
            .collect();
        assert_eq!(names.len(), page.icons.len());
        for (name, icon) in names.iter().zip(&page.icons) {
            assert!(icon.rect.x < name.x && name.x - icon.rect.x < 22.0);
            assert!((icon.rect.y - name.y).abs() < 11.0, "{icon:?} {name:?}");
            assert!(icon.rect.y + icon.rect.h <= s.page.1 - mm_to_pt(10.0) + 1e-9);
        }
    }
}

// ---- from the document ----

const MAP: &str = "/maps/map";

fn doc() -> Doc {
    let mut d = Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap();
    d.run("node.add", &json!({ "parent": "/maps", "type": "map" }))
        .unwrap();
    d
}

fn set(d: &mut Doc, at: &str, key: &str, value: serde_json::Value) {
    d.run(
        "value.set",
        &json!({ "at": at, "key": key, "value": value }),
    )
    .unwrap();
}

#[test]
fn a_fresh_document_lays_out_a_16_10_map_at_the_top_of_an_a5_page() {
    let d = doc();
    let s = sheet(&d, MAP, 1).unwrap();
    near(s.page.0, mm_to_pt(148.0));
    let [x, y, w, h] = map_mm(&s);
    near(x, 10.0);
    near(y, 10.0);
    near(w, 128.0);
    near(h, 80.0);
    assert!(s.key.is_empty());
    assert!(sheet(&d, "/maps/nope", 1).is_none());
    assert!(sheet(&d, CAMPAIGN, 1).is_none(), "not a map");
}

#[test]
fn the_page_the_paper_and_the_layout_come_from_the_document() {
    let mut d = doc();
    set(&mut d, CAMPAIGN, "pageSize", json!("a4"));
    set(&mut d, CAMPAIGN, "pageOrientation", json!("landscape"));
    set(&mut d, CAMPAIGN, "pageMargin", json!(2.0));
    let paper = format!("{MAP}/paper");
    set(&mut d, &paper, "aspect", json!("square"));
    set(&mut d, MAP, "layout", json!("map-bottom"));
    let spec = PageSpec::read(&d);
    assert_eq!(spec, page(PageSize::A4, true, 2.0));
    let s = sheet(&d, MAP, 1).unwrap();
    // a square on landscape A4 with a 2 mm margin fills the height, so the layout's place makes no difference
    let [x, y, w, h] = map_mm(&s);
    near(w, 206.0);
    near(h, 206.0);
    near(y, 2.0);
    near(x, 2.0 + (293.0 - 206.0) / 2.0);
}

#[test]
fn a_portrait_paper_turns_the_aspect_over() {
    let mut d = doc();
    let paper = format!("{MAP}/paper");
    set(&mut d, &paper, "orientation", json!("portrait"));
    let s = sheet(&d, MAP, 1).unwrap();
    // 10:16 on A5 inside 10 mm margins (128 x 190): height-limited, 118.75 wide
    let [_, _, w, h] = map_mm(&s);
    near(w / h, 0.625);
    near(h, 190.0);
    for aspect in ASPECTS {
        set(&mut d, &paper, "aspect", json!(aspect));
        assert!(sheet(&d, MAP, 1).is_some());
    }
}

#[test]
fn the_maps_key_is_laid_out_without_its_hidden_places() {
    let mut d = doc();
    d.run("node.add", &json!({ "parent": MAP, "type": "locations" }))
        .unwrap();
    let layer = format!("{MAP}/locations");
    for name in ["Reedwall Keep", "Sunken Chapel"] {
        d.run(
            "locations.add",
            &json!({ "at": layer, "q": 0, "r": 0, "name": name }),
        )
        .unwrap();
    }
    let chapel = d.tree().at(&layer).unwrap().order("locations")[1].path();
    set(&mut d, &chapel.to_string(), "hidden", json!(true));
    let s = sheet(&d, MAP, 1).unwrap();
    let texts: Vec<String> = s
        .key
        .iter()
        .flat_map(|p| &p.runs)
        .map(|r| r.text.clone())
        .collect();
    assert!(texts.iter().any(|t| t == "Reedwall Keep"));
    assert!(!texts.iter().any(|t| t == "Sunken Chapel"));
}

#[test]
fn a_places_icon_reaches_the_sheet_by_the_path_as_written() {
    let mut d = doc();
    d.run("node.add", &json!({ "parent": MAP, "type": "locations" }))
        .unwrap();
    let layer = format!("{MAP}/locations");
    d.run(
        "locations.add",
        &json!({ "at": layer, "q": 0, "r": 0, "name": "The Light" }),
    )
    .unwrap();
    let dir = std::env::temp_dir().join(format!("mt-print-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("light.svg");
    std::fs::write(
        &file,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 8"><rect width="4" height="8"/></svg>"#,
    )
    .unwrap();
    let file = file.to_str().unwrap().to_string();
    let at = format!("{layer}/location");
    d.run("location.set-icon", &json!({ "at": at, "file": file }))
        .unwrap();
    let key = super::locations::key(&d, MAP).unwrap();
    assert_eq!(key.entries[0].icon.as_deref(), Some(file.as_str()));
    // without its mask the number prints; with it, the icon
    let plain = sheet(&d, MAP, 1).unwrap();
    assert!(plain.icons.is_empty() && plain.key[0].icons.is_empty());
    let icons = Icons::from([(file, mask_of(256, 512))]);
    let s = sheet_with(&d, MAP, &icons, 1).unwrap();
    assert_eq!(s.key[0].icons.len(), 1);
    assert!(!s.key[0].runs.iter().any(|r| r.text == "1"));
    assert_eq!(s.map, plain.map);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Three columns on A5: too narrow for a name and its hex and category on one line.
fn named_sheet(entries: u32, at: Option<&str>, category: &str) -> Sheet {
    let mut key = key_of(entries);
    for e in &mut key.entries {
        e.at = at.map(str::to_string);
        e.category = category.into();
    }
    lay_out(
        page(PageSize::A5, false, 10.0),
        1.6,
        MapLayout::Top(3),
        Some(&key),
    )
}

#[test]
fn a_hexs_name_is_set_in_grey_before_the_category() {
    let tags = |category: &str, description: &str| -> Vec<(String, bool)> {
        let mut key = key_of(1);
        key.entries[0].at = Some("C4".into());
        key.entries[0].category = category.into();
        key.entries[0].description = description.into();
        lay_out(a4(10.0), 1.6, MapLayout::Alone, Some(&key)).key[0]
            .runs
            .iter()
            .skip(3)
            .map(|r| (r.text.clone(), r.grey))
            .collect()
    };
    assert_eq!(tags("Shrine", ""), [("C4 \u{b7} Shrine".to_string(), true)]);
    assert_eq!(tags("", ""), [("C4".to_string(), true)]);
}

#[test]
fn a_long_category_wraps_under_the_name() {
    let s = named_sheet(
        1,
        Some("AA12"),
        "Waystation of the long drowned pilgrim road",
    );
    let grey: Vec<_> = s.key[0].runs.iter().filter(|r| r.grey).collect();
    assert!(grey.len() > 1, "{grey:?}");
    let name = s.key[0].runs.iter().find(|r| r.text == "Place 1").unwrap();
    assert!(grey.iter().all(|r| r.x == name.x && r.y > name.y));
    assert!(grey[0].text.starts_with("AA12 \u{b7} "));
    let note = s.key[0]
        .runs
        .iter()
        .find(|r| r.text.starts_with("Held"))
        .unwrap();
    assert!(note.y > grey.last().unwrap().y);
}

#[test]
fn the_line_under_a_name_counts_towards_the_page() {
    let bottom = mm_to_pt(210.0 - 10.0);
    let long = "Waystation of the long drowned pilgrim road";
    // with a hex's name and without
    for (at, category) in [(Some("AA12"), long), (None, "Waystation of the road")] {
        let s = named_sheet(60, at, category);
        assert!(s.key.len() > 1);
        let mut names = 0;
        for p in &s.key {
            for r in &p.runs {
                assert!(r.y <= bottom, "{} at {}", r.text, r.y);
                names += u32::from(r.text.starts_with("Place "));
            }
        }
        assert_eq!(names, 60);
    }
}

/// Orientation decides which way up, however the aspect is written: `18:5` is written wide
/// and `77:108` tall.
#[test]
fn long_and_page_stand_up_in_portrait_and_lie_down_in_landscape() {
    let mut d = doc();
    let paper = format!("{MAP}/paper");
    for (aspect, short) in [
        ("18:5", 1200.0 * 5.0 / 18.0),
        ("77:108", 1200.0 * 77.0 / 108.0),
    ] {
        set(&mut d, &paper, "aspect", json!(aspect));
        for (orientation, w, h) in [("landscape", 1200.0, short), ("portrait", short, 1200.0)] {
            set(&mut d, &paper, "orientation", json!(orientation));
            let map = d.tree().at(MAP).unwrap();
            let sheet = paper_of(&map);
            let size = paper_size(sheet.as_ref());
            near(size.w, w);
            near(size.h, h);
            near(paper_trim(sheet.as_ref()), 1200.0 / 72.0);
        }
    }
}

/// With its bleed Long is 216 x 60 mm and Page 154 x 216 mm: 3 mm is the trim on both.
#[test]
fn a_new_shape_on_a_very_long_side_lays_out_on_the_page() {
    let mut d = doc();
    let paper = format!("{MAP}/paper");
    set(&mut d, &paper, "aspect", json!("18:5"));
    for (orientation, ratio) in [("landscape", 3.6), ("portrait", 1.0 / 3.6)] {
        set(&mut d, &paper, "orientation", json!(orientation));
        for layout in MAP_LAYOUTS {
            set(&mut d, MAP, "layout", json!(layout));
            let s = sheet(&d, MAP, 1).unwrap();
            let [x, y, w, h] = map_mm(&s);
            near(w / h, ratio);
            if s.bled {
                continue;
            }
            assert!(x >= 10.0 - 1e-6 && y >= 10.0 - 1e-6);
            assert!(x + w <= 138.0 + 1e-6 && y + h <= 200.0 + 1e-6);
        }
    }
}

// ---- side and band layouts (epic 40) ----

const STRIP: Shape = Shape {
    ratio: 5.0 / 18.0,
    cut: Some(Cut::Long),
};
const BAND: Shape = Shape {
    ratio: 18.0 / 5.0,
    cut: Some(Cut::Long),
};
const WHOLE: Shape = Shape {
    ratio: 77.0 / 108.0,
    cut: Some(Cut::Page),
};

fn a5(landscape: bool) -> PageSpec {
    page(PageSize::A5, landscape, 10.0)
}

fn rect_mm(s: &Sheet, want: [f64; 4]) {
    for (got, want) in map_mm(s).into_iter().zip(want) {
        assert!(
            (got - want).abs() < 0.001,
            "{:?} at {got} vs {want}",
            map_mm(s)
        );
    }
}

/// Every line and icon of the key is inside the margins, and off the map on its page.
fn key_is_clear(s: &Sheet, margin_mm: f64) {
    let margin = mm_to_pt(margin_mm);
    for p in &s.key {
        let boxes = p
            .runs
            .iter()
            .map(|r| {
                let wide = text_width(&r.text, r.size) * if r.bold { 1.1 } else { 1.0 };
                (r.x, r.y - r.size, r.x + wide, r.y)
            })
            .chain(p.icons.iter().map(|i| {
                let r = i.rect;
                (r.x, r.y, r.x + r.w, r.y + r.h)
            }));
        for (l, t, r, b) in boxes {
            assert!(
                l >= margin - 1e-6 && r <= s.page.0 - margin + 1e-6,
                "{l} {r}"
            );
            assert!(
                t >= margin - 1e-6 && b <= s.page.1 - margin + 1e-6,
                "{t} {b}"
            );
            if p.on_map_page {
                let m = s.map;
                assert!(
                    r <= m.x || l >= m.x + m.w || b <= m.y || t >= m.y + m.h,
                    "({l} {t} {r} {b}) on the map {m:?}"
                );
            }
        }
    }
}

/// How many columns a page of the key is set in, by the places its names start at.
fn columns_of(p: &super::print::KeyPage) -> usize {
    let mut xs: Vec<i64> = p
        .runs
        .iter()
        .filter(|r| r.bold && r.text.starts_with("Place "))
        .map(|r| r.x.round() as i64)
        .collect();
    xs.sort_unstable();
    xs.dedup();
    xs.len()
}

/// The trim of a bled map lands on the page's edge: 3 mm past it on A5, 4.2 on A4.
#[test]
fn a_long_map_at_the_side_runs_past_the_page_by_its_trim() {
    let s = lay_out(a5(false), STRIP, MapLayout::Outer, None);
    assert!(s.bled);
    // 216 x 60 mm, centred down the page, 3 mm past the right
    rect_mm(&s, [148.0 + 3.0 - 60.0, -3.0, 60.0, 216.0]);
    let s = lay_out(a5(false), STRIP, MapLayout::Inner, None);
    rect_mm(&s, [-3.0, -3.0, 60.0, 216.0]);

    let s = lay_out(a4(10.0), STRIP, MapLayout::Outer, None);
    let long = 297.0 * 36.0 / 35.0;
    let trim = long / 72.0;
    rect_mm(
        &s,
        [
            210.0 + trim - long * 5.0 / 18.0,
            -trim,
            long * 5.0 / 18.0,
            long,
        ],
    );
    assert!((trim - 4.243).abs() < 0.001, "{trim}");
}

#[test]
fn a_long_map_in_a_band_runs_past_the_top_and_both_sides() {
    let s = lay_out(a5(true), BAND, MapLayout::Band, None);
    assert!(s.bled);
    rect_mm(&s, [-3.0, -3.0, 216.0, 60.0]);
    let s = lay_out(page(PageSize::A4, true, 10.0), BAND, MapLayout::Band, None);
    let long = 297.0 * 36.0 / 35.0;
    rect_mm(&s, [-long / 72.0, -long / 72.0, long, long * 5.0 / 18.0]);
}

/// Page fills a page turned the same way, map alone; its long side runs past by the trim.
#[test]
fn a_page_map_alone_fills_a_page_turned_the_same_way() {
    let s = lay_out(a5(false), WHOLE, MapLayout::Alone, None);
    assert!(s.bled);
    rect_mm(&s, [-3.0, -3.0, 154.0, 216.0]);
    for (spec, layout) in [
        (a5(true), MapLayout::Alone),
        (a5(false), MapLayout::Top(1)),
        (a5(false), MapLayout::Outer),
    ] {
        let s = lay_out(spec, WHOLE, layout, None);
        assert!(!s.bled, "{layout:?}");
    }
}

#[test]
fn anything_else_in_a_side_or_band_layout_stays_inside_the_margins() {
    let share = 0.385;
    // not a Long map
    let square = lay_out(a5(false), 1.0, MapLayout::Outer, None);
    assert!(!square.bled);
    rect_mm(
        &square,
        [138.0 - share * 148.0, 10.0, share * 148.0, share * 148.0],
    );
    let inner = lay_out(a5(false), 1.0, MapLayout::Inner, None);
    near(map_mm(&inner)[0], 10.0);
    let banded = lay_out(a5(true), 1.6, MapLayout::Band, None);
    let h = share * 148.0;
    rect_mm(&banded, [(210.0 - h * 1.6) / 2.0, 10.0, h * 1.6, h]);
    // a Long map turned the wrong way
    let lying = lay_out(a5(false), BAND, MapLayout::Outer, None);
    assert!(!lying.bled);
    rect_mm(
        &lying,
        [
            138.0 - share * 148.0,
            10.0,
            share * 148.0,
            share * 148.0 / 3.6,
        ],
    );
    let standing = lay_out(a5(true), STRIP, MapLayout::Band, None);
    assert!(!standing.bled);
    rect_mm(&standing, [(210.0 - h / 3.6) / 2.0, 10.0, h / 3.6, h]);
}

#[test]
fn the_key_stands_14_pt_from_the_map_and_never_on_it() {
    let mut key = key_of(60);
    key.map = "The Drowned Marches of Eastern Vellmark and the Sallow Fen".into();
    key.entries[0].name = "The Lighthouse at the End of the Long Spit of Gravel".into();
    let cases = [
        (STRIP, MapLayout::Outer, false, 1, 1),
        (STRIP, MapLayout::Inner, false, 1, 1),
        (BAND, MapLayout::Band, true, 3, 3),
    ];
    for (shape, layout, landscape, a5_cols, full_cols) in cases {
        for size in [PageSize::A5, PageSize::A4] {
            let s = lay_out(page(size, landscape, 10.0), shape, layout, Some(&key));
            key_is_clear(&s, 10.0);
            assert!(s.key.len() > 1);
            assert!(s.key[0].on_map_page && !s.key[1].on_map_page);
            if size == PageSize::A5 {
                assert_eq!(columns_of(&s.key[0]), a5_cols, "{layout:?}");
                if full_cols > 1 {
                    assert_eq!(columns_of(&s.key[1]), full_cols, "{layout:?}");
                }
            }
            let x0 = s.key[0].runs[0].x;
            let top = s.key[0].runs[0].y - 16.0;
            match layout {
                MapLayout::Outer => near(x0, mm_to_pt(10.0)),
                MapLayout::Inner => near(x0, s.map.x + s.map.w + 14.0),
                _ => near(top, s.map.y + s.map.h + 14.0),
            }
        }
    }
    // the pages it runs on to are the whole width: two columns on A5 portrait
    let s = lay_out(a5(false), STRIP, MapLayout::Outer, Some(&key));
    assert_eq!(columns_of(&s.key[1]), 2);
}

/// A PDF's even pages are left ones: outer is their left, and the key takes the other side.
#[test]
fn outer_and_inner_change_sides_with_the_page() {
    let mut d = doc();
    let paper = format!("{MAP}/paper");
    set(&mut d, &paper, "aspect", json!("18:5"));
    set(&mut d, &paper, "orientation", json!("portrait"));
    d.run("node.add", &json!({ "parent": MAP, "type": "locations" }))
        .unwrap();
    for q in 0..3 {
        d.run(
            "locations.add",
            &json!({ "at": format!("{MAP}/locations"), "q": q, "r": 0, "name": format!("Place {q}") }),
        )
        .unwrap();
    }
    for (layout, right_on_odd) in [("map-outer", true), ("map-inner", false)] {
        set(&mut d, MAP, "layout", json!(layout));
        for number in 1..=4 {
            let s = sheet(&d, MAP, number).unwrap();
            let right = (number % 2 == 1) == right_on_odd;
            let [x, _, w, _] = map_mm(&s);
            near(x, if right { 148.0 + 3.0 - 60.0 } else { -3.0 });
            near(w, 60.0);
            let key = s.key[0].runs[0].x;
            if right {
                near(key, mm_to_pt(10.0));
            } else {
                near(key, s.map.x + s.map.w + 14.0);
            }
            key_is_clear(&s, 10.0);
        }
    }
}

#[test]
fn only_the_side_layouts_turn_on_a_left_page() {
    for name in MAP_LAYOUTS {
        let layout = MapLayout::parse(name).unwrap();
        assert_eq!(layout.on_page(1), layout);
        let turned = match layout {
            MapLayout::Outer => MapLayout::Inner,
            MapLayout::Inner => MapLayout::Outer,
            other => other,
        };
        assert_eq!(layout.on_page(2), turned);
    }
}

#[test]
fn a_campaign_has_no_bleed_until_it_says_so() {
    let mut d = doc();
    assert!(!PageSpec::read(&d).bleed);
    assert_eq!(sheet(&d, MAP, 1).unwrap().bleed, 0.0);
    set(&mut d, "/campaign/campaign", "bleed", json!(true));
    near(sheet(&d, MAP, 1).unwrap().bleed, mm_to_pt(3.0));
    set(&mut d, "/campaign/campaign", "pageSize", json!("a4"));
    near(sheet(&d, MAP, 1).unwrap().bleed, mm_to_pt(3.0));
}

/// The layouts from before are where they were (e5ae314), for every shape.
#[test]
fn the_older_layouts_are_unmoved_by_a_shapes_cut() {
    for layout in [MapLayout::Top(1), MapLayout::Top(3), MapLayout::Bottom] {
        for shape in [STRIP, BAND, WHOLE] {
            let s = lay_out(a5(false), shape, layout, None);
            assert!(!s.bled);
            assert_eq!(s.map, lay_out(a5(false), shape.ratio, layout, None).map);
        }
    }
    let s = lay_out(a5(false), 1.6, MapLayout::Top(1), None);
    rect_mm(&s, [10.0, 10.0, 128.0, 80.0]);
    let s = lay_out(a5(false), 1.6, MapLayout::Bottom, None);
    rect_mm(&s, [10.0, 120.0, 128.0, 80.0]);
    let s = lay_out(a5(false), 1.6, MapLayout::Alone, None);
    rect_mm(&s, [10.0, 65.0, 128.0, 80.0]);
}

#[test]
fn a_dark_paper_gets_an_ink_that_reads() {
    let c = |v: f64| [v, v, v, 1.0];
    // a readable ink is kept, and its grey is fainter
    let day = Inks::of(c(1.0), [0.06, 0.15, 0.18, 1.0]);
    assert_eq!(day.ink, [0.06, 0.15, 0.18]);
    assert!(contrast(day.grey, day.ground) >= 3.0);
    assert!(contrast(day.grey, day.ground) < contrast(day.ink, day.ground));
    // dark on dark turns white, light on light turns black
    assert_eq!(Inks::of(c(0.1), c(0.2)).ink, [1.0; 3]);
    assert_eq!(Inks::of(c(0.95), c(0.9)).ink, [0.0; 3]);
    // where fading would lose it, the grey parts take the full ink
    let mid = Inks::of(c(0.47), c(0.0));
    assert_eq!(mid.grey, mid.ink);
    for paper in 0..=20 {
        let i = Inks::of(c(f64::from(paper) / 20.0), c(0.2));
        assert!(contrast(i.ink, i.ground) >= 4.5, "{paper}");
        assert!(contrast(i.grey, i.ground) >= 3.0, "{paper}");
    }
}

#[test]
fn the_pages_take_the_papers_colour_and_the_grids_ink() {
    let mut d = doc();
    set(
        &mut d,
        &format!("{MAP}/paper"),
        "color",
        json!([0.9, 0.9, 0.8, 1.0]),
    );
    let grid = format!("{MAP}/hexgrid");
    set(&mut d, &grid, "usePaletteColor", json!(false));
    set(&mut d, &grid, "color", json!([0.0, 0.0, 0.4, 1.0]));
    let s = sheet(&d, MAP, 1).unwrap();
    assert_eq!(s.inks.ground, [0.9, 0.9, 0.8]);
    assert_eq!(s.inks.ink, [0.0, 0.0, 0.4]);
    // following the setting, its grid line
    set(&mut d, &grid, "usePaletteColor", json!(true));
    assert_eq!(sheet(&d, MAP, 1).unwrap().inks.ink, [0.2; 3]);
}

/// A changed aspect leaves the paint where it is: hexes are kept by q and r from the middle.
#[test]
fn a_changed_aspect_keeps_the_painted_hexes_and_undoes() {
    let mut d = doc();
    d.run("node.add", &json!({ "parent": MAP, "type": "freeform" }))
        .unwrap();
    let layer = format!("{MAP}/freeform");
    d.run(
        "freeform.paint",
        &json!({ "at": layer, "cells": [{ "q": 15, "r": 0, "terrainId": "blood-mires" }] }),
    )
    .unwrap();
    let painted = |d: &Doc| {
        let layer = d.tree().at(&layer).unwrap();
        format!(
            "{:?}",
            layer
                .children()
                .map(|c| (c.name().to_string(), c.value("cells")))
                .collect::<Vec<_>>()
        )
    };
    let before = painted(&d);
    set(&mut d, &format!("{MAP}/paper"), "aspect", json!("18:5"));
    set(
        &mut d,
        &format!("{MAP}/paper"),
        "orientation",
        json!("portrait"),
    );
    assert_eq!(painted(&d), before);
    d.undo().unwrap();
    d.undo().unwrap();
    let map = d.tree().at(MAP).unwrap();
    let size = paper_size(paper_of(&map).as_ref());
    assert_eq!((size.w, size.h), (1200.0, 750.0));
    assert_eq!(painted(&d), before);
}
