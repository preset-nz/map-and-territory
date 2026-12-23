//! A location's icon (epic 39 story 1): the file checks, the mask, and `location.set-icon`.

use std::path::PathBuf;

use rhizome_core::IdSource;
use rhizome_pom::{Document, MemoryStore};
use serde_json::{json, Value as Json};

use super::icon::{mask, mask_file, Mask, MASK_SIDE};
use super::MapAndTerritory;

type Doc = Document<MapAndTerritory>;

const PLACE: &str = "/maps/map/locations/location";

fn doc() -> Doc {
    let mut d = Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap();
    d.run("node.add", &json!({ "parent": "/maps", "type": "map" }))
        .unwrap();
    d.run(
        "node.add",
        &json!({ "parent": "/maps/map", "type": "locations" }),
    )
    .unwrap();
    d.run(
        "locations.add",
        &json!({ "at": "/maps/map/locations", "q": 0, "r": 0 }),
    )
    .unwrap();
    d
}

fn dir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("mt-icon-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// The left half of a 100 by 50 page.
const HALF: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 50">
<rect width="50" height="50" fill="#c00"/></svg>"##;

fn svg(body: &str) -> Vec<u8> {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 10 10">{body}</svg>"#)
        .into_bytes()
}

fn png(w: u32, h: u32, colour: png::ColorType, pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(colour);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(pixels).unwrap();
    out
}

/// A `w` by `h` PNG, opaque on the left half and clear on the right.
fn half_png(w: u32, h: u32) -> Vec<u8> {
    let pixels: Vec<u8> = (0..w * h)
        .flat_map(|i| [200, 0, 0, if i % w < w / 2 { 255 } else { 0 }])
        .collect();
    png(w, h, png::ColorType::Rgba, &pixels)
}

fn at(m: &Mask, x: u32, y: u32) -> u8 {
    m.alpha[(y * m.width + x) as usize]
}

/// The left half inked, the right clear, whatever the source was.
fn assert_half(m: &Mask) {
    assert_eq!((m.width, m.height), (MASK_SIDE, MASK_SIDE / 2));
    assert_eq!(m.alpha.len(), (m.width * m.height) as usize);
    for y in [0, 100, 255] {
        assert_eq!((at(m, 0, y), at(m, 200, y)), (255, 255));
        assert_eq!((at(m, 312, y), at(m, 511, y)), (0, 0));
    }
}

fn set(d: &mut Doc, file: Json) -> rhizome_pom::Result<rhizome_pom::Outcome> {
    d.run("location.set-icon", &json!({ "at": PLACE, "file": file }))
}

fn icon(d: &Doc) -> Option<String> {
    d.tree()
        .at(PLACE)
        .and_then(|n| n.reference("icon").and_then(|r| r.file.clone()))
}

fn refused(bytes: &[u8], why: &str) {
    let e = mask(bytes).unwrap_err();
    assert!(e.contains(why), "{e}");
}

#[test]
fn an_svgs_mask_is_its_shape_on_its_own_page() {
    let m = mask(HALF.as_bytes()).unwrap();
    assert_half(&m);
    assert_eq!(m, mask(HALF.as_bytes()).unwrap());
}

#[test]
fn a_pngs_mask_is_its_alpha_grown_or_shrunk() {
    for (w, h) in [(8, 4), (512, 256), (2000, 1000)] {
        assert_half(&mask(&half_png(w, h)).unwrap());
    }
    let tall = mask(&half_png(100, 400)).unwrap();
    assert_eq!((tall.width, tall.height), (128, MASK_SIDE));
}

#[test]
fn a_masks_png_holds_its_alpha() {
    let m = mask(HALF.as_bytes()).unwrap();
    // the PNG is itself an icon, with the same shape
    assert_eq!(mask(&m.to_png().unwrap()).unwrap(), m);
}

#[test]
fn other_files_and_opaque_pngs_are_refused() {
    let jpeg = [
        0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc0, 0, 11, 8, 0, 8, 0, 8, 1, 0, 0, 0, 0,
    ];
    refused(&jpeg, "isn't an SVG or a PNG");
    refused(b"just some text", "isn't an SVG or a PNG");
    refused(&[0xff, 0x00, 0x12], "isn't an SVG or a PNG");
    refused(b"<html></html>", "isn't an SVG or a PNG");
    refused(&png(2, 1, png::ColorType::Rgb, &[0; 6]), "no transparency");
    refused(
        &png(2, 1, png::ColorType::Rgba, &[0, 0, 0, 255, 9, 9, 9, 255]),
        "no transparency",
    );
    refused(
        &png(2, 1, png::ColorType::Rgba, &[0; 8]),
        "transparent all over",
    );
    refused(&svg(""), "draws nothing");
    refused(&svg(r#"<text x="1" y="5">Light</text>"#), "draws nothing");
}

#[test]
fn large_files_are_refused() {
    refused(&vec![b' '; (16 << 20) + 1], "over 16 MB");
    refused(&half_png(4097, 2), "the most is 4096");
    for size in [
        r#"width="1000000000" height="10""#,
        r#"width="10" height="4097""#,
        r#"viewBox="0 0 1e30 1e30""#,
    ] {
        let s = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" {size}><rect width="5" height="5"/></svg>"#
        );
        refused(s.as_bytes(), "the most is 4096");
    }
    // a sliver still has a pixel across
    let sliver = br#"<svg xmlns="http://www.w3.org/2000/svg" width="4096" height="0.5"><rect width="4096" height="1"/></svg>"#;
    let m = mask(sliver).unwrap();
    assert_eq!((m.width, m.height), (MASK_SIDE, 1));
}

#[test]
fn broken_files_are_errors() {
    for bytes in [HALF.as_bytes(), &half_png(16, 16)] {
        for cut in [1, 9, 24, 30, bytes.len() / 2, bytes.len() - 8] {
            let _ = mask(&bytes[..cut]);
        }
        let mut garbled = bytes.to_vec();
        for i in (26..garbled.len()).step_by(7) {
            garbled[i] ^= 0x5a;
        }
        let _ = mask(&garbled);
    }
}

#[test]
fn an_svg_reads_nothing_outside_itself() {
    // both exist and would be drawn if followed: a picture and a drawing
    let dir = dir("linked");
    let raster = dir.join("square.png");
    std::fs::write(&raster, half_png(8, 8)).unwrap();
    let vector = dir.join("square.svg");
    std::fs::write(&vector, svg(r#"<rect width="10" height="10"/>"#)).unwrap();
    for href in [
        raster.to_str().unwrap(),
        vector.to_str().unwrap(),
        "https://example.invalid/a.png",
        "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI4IiBoZWlnaHQ9IjgiPjxyZWN0IHdpZHRoPSI4IiBoZWlnaHQ9IjgiLz48L3N2Zz4=",
    ] {
        let image = format!(r#"<image xlink:href="{href}" width="10" height="10"/>"#);
        refused(&svg(&image), "draws nothing");
        // beside a shape, only the shape is drawn
        let m = mask(&svg(&format!(r#"{image}<rect width="5" height="10"/>"#))).unwrap();
        assert_eq!((at(&m, 100, 100), at(&m, 400, 100)), (255, 0));
    }
}

#[test]
fn what_costs_without_limit_is_refused() {
    refused(
        br#"<!DOCTYPE svg [<!ENTITY a "aaaa">]><svg xmlns="http://www.w3.org/2000/svg"/>"#,
        "entities",
    );
    let square = r#"<rect width="10" height="10"/>"#;
    refused(
        &svg(&format!(
            r##"<pattern id="p" width="1000000" height="1000000" patternUnits="userSpaceOnUse">{square}</pattern><rect width="10" height="10" fill="url(#p)"/>"##
        )),
        "pattern",
    );
    refused(
        &svg(
            r##"<filter id="f"><feMorphology radius="100000"/></filter><rect width="10" height="10" filter="url(#f)"/>"##,
        ),
        "filter",
    );
    refused(
        &svg(r##"<marker id="m"/><path d="M0 0L9 9" marker-end="url(#m)"/>"##),
        "markers",
    );
    refused(&svg(&square.repeat(20_001)), "too many parts");
    // each level draws the one before ten times: a billion squares from a page of text
    let mut bomb = format!(r#"<g id="l0">{square}</g>"#);
    for i in 1..10 {
        let uses = format!(r##"<use href="#l{}"/>"##, i - 1).repeat(10);
        bomb.push_str(&format!(r#"<g id="l{i}">{uses}</g>"#));
    }
    refused(&svg(&format!("<defs>{bomb}</defs><use href=\"#l9\"/>")), "");
    // nesting past the limit is refused rather than followed
    let deep = format!("{}{square}{}", "<g>".repeat(5000), "</g>".repeat(5000));
    refused(&svg(&deep), "isn't an SVG");
    // and the longest chain of clip paths allowed is walked without trouble
    let chain: String = (0..256)
        .map(|i| {
            format!(
                r##"<clipPath id="c{i}" clip-path="url(#c{})">{square}</clipPath>"##,
                i + 1
            )
        })
        .collect();
    assert!(mask(&svg(&format!(
        r##"{chain}<rect width="10" height="10" clip-path="url(#c0)"/>"##
    )))
    .is_ok());
}

#[test]
fn set_icon_takes_an_svg_or_a_png_and_null_and_undo_take_it_back() {
    let dir = dir("set");
    let (drawing, picture) = (dir.join("light.svg"), dir.join("wreck.png"));
    std::fs::write(&drawing, HALF).unwrap();
    std::fs::write(&picture, half_png(32, 32)).unwrap();
    let mut d = doc();
    set(&mut d, json!(drawing.to_str().unwrap())).unwrap();
    assert_eq!(icon(&d).as_deref(), drawing.to_str());
    assert_eq!(d.tree().undo_label(), Some("Set Icon"));
    set(&mut d, json!(picture.to_str().unwrap())).unwrap();
    assert_eq!(icon(&d).as_deref(), picture.to_str());
    set(&mut d, Json::Null).unwrap();
    assert_eq!(icon(&d), None);
    assert_eq!(d.tree().undo_label(), Some("Clear Icon"));
    d.undo().unwrap();
    assert_eq!(icon(&d).as_deref(), picture.to_str());
    d.undo().unwrap();
    assert_eq!(icon(&d).as_deref(), drawing.to_str());
    d.undo().unwrap();
    assert_eq!(icon(&d), None);
}

#[test]
fn a_refused_file_changes_nothing() {
    let dir = dir("refused");
    let liar = dir.join("liar.svg");
    std::fs::write(&liar, png(1, 1, png::ColorType::Rgb, &[0; 3])).unwrap();
    let mut d = doc();
    let before = d.tree().undo_label().map(str::to_owned);
    for file in [&liar, &dir.join("gone.svg"), &dir] {
        assert!(set(&mut d, json!(file.to_str().unwrap())).is_err());
    }
    assert_eq!(icon(&d), None);
    assert_eq!(d.tree().undo_label(), before.as_deref());
    assert!(d
        .run(
            "location.set-icon",
            &json!({ "at": "/maps/map", "file": null })
        )
        .is_err());
}

#[test]
fn a_relative_path_resolves_against_the_campaign_and_is_kept_as_written() {
    let dir = dir("relative");
    std::fs::create_dir_all(dir.join("icons")).unwrap();
    std::fs::write(dir.join("icons/light.svg"), HALF).unwrap();
    let mut d = doc();
    let e = set(&mut d, json!("icons/light.svg")).unwrap_err();
    assert!(e.to_string().contains("save the campaign first"), "{e}");
    d.save_as(dir.join("beach.campaign").to_str().unwrap())
        .unwrap();
    set(&mut d, json!("icons/light.svg")).unwrap();
    assert_eq!(icon(&d).as_deref(), Some("icons/light.svg"));
    assert!(mask_file(&dir.join("icons/light.svg")).is_ok());
}

/// A square's outline fills to the square, its own ink included; a gap in it lets the flood in
/// and leaves the ink alone; a slanted side holds, though its pixels only meet at corners.
#[test]
fn the_insides_are_what_the_outline_closes_off() {
    let grid = |rows: [&str; 6]| Mask {
        width: 7,
        height: 6,
        alpha: rows
            .concat()
            .bytes()
            .map(|c| match c {
                b'#' => 255,
                b'+' => 127,
                _ => 0,
            })
            .collect(),
    };
    let closed = grid([
        ".......", ".#####.", ".#...#.", ".#.+.#.", ".#####.", ".......",
    ]);
    let filled = grid([
        ".......", ".#####.", ".#####.", ".#####.", ".#####.", ".......",
    ]);
    assert_eq!(closed.insides(), filled);

    let open = grid([
        ".......", ".##+##.", ".#...#.", ".#...#.", ".#####.", ".......",
    ]);
    let ink = grid([
        ".......", ".##.##.", ".#...#.", ".#...#.", ".#####.", ".......",
    ]);
    assert_eq!(open.insides(), ink);

    let slanted = grid([
        "...#...", "..#.#..", ".#...#.", "..#.#..", "...#...", ".......",
    ]);
    let diamond = grid([
        "...#...", "..###..", ".#####.", "..###..", "...#...", ".......",
    ]);
    assert_eq!(slanted.insides(), diamond);
}
