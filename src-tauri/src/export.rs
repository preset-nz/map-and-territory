//! Export's native half (epic 07): the Save dialog and the file write. The webview draws the
//! PNG and hands the bytes over; it has no fs plugin, so nothing else can write to disk.

use map_and_territory_model::icon;
use map_and_territory_model::print::{BookletPage, Icons, Sheet, PRINT_DPI};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Runtime};
use tauri_plugin_dialog::DialogExt;

use crate::document::DocumentHost;
use crate::pdf::build_pdf;

/// `path` with `ext` added when the user typed a name without an extension.
fn with_ext(path: PathBuf, ext: &str) -> PathBuf {
    if path.extension().is_none() {
        path.with_extension(ext)
    } else {
        path
    }
}

/// Decodes the webview's `encodeURIComponent` of a path.
fn percent_decode(s: &str) -> Result<String, String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3).ok_or("bad path header")?;
            out.push(u8::from_str_radix(hex, 16).map_err(|_| "bad path header")?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "bad path header".to_string())
}

/// Writes `bytes` to `path`, adding `ext` to a bare name.
fn write_file(path: &Path, ext: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let path = with_ext(path.to_path_buf(), ext);
    std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// The extension and filter label of an export format: `png` or `pdf`.
fn format_info(format: &str) -> Result<(&'static str, &'static str), String> {
    match format {
        "png" => Ok(("png", "PNG image")),
        "pdf" => Ok(("pdf", "PDF document")),
        other => Err(format!("unknown export format {other}")),
    }
}

/// The Save dialog for an export of `format` (`png` or `pdf`), starting in `dir` when it is
/// given and exists. `None` when cancelled. Async so the blocking dialog never sits on the main thread.
#[tauri::command]
pub async fn export_choose_file<R: Runtime>(
    app: AppHandle<R>,
    name: String,
    dir: Option<String>,
    format: String,
) -> Result<Option<String>, String> {
    let (ext, label) = format_info(&format)?;
    let mut panel = app
        .dialog()
        .file()
        .set_file_name(name)
        .add_filter(label, &[ext]);
    if let Some(dir) = dir.filter(|d| Path::new(d).is_dir()) {
        panel = panel.set_directory(dir);
    }
    Ok(panel
        .blocking_save_file()
        .and_then(|p| p.into_path().ok())
        .map(|p| with_ext(p, ext).to_string_lossy().into_owned()))
}

/// Writes the request body to the path in the `path` header (percent-encoded).
#[tauri::command]
pub fn export_write_file(request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("expected the PNG as raw bytes".into());
    };
    let header = request
        .headers()
        .get("path")
        .and_then(|v| v.to_str().ok())
        .ok_or("missing path header")?;
    write_file(Path::new(&percent_decode(header)?), "png", bytes).map(|_| ())
}

/// One entry of a PDF request's manifest: a map's path and the byte length of its PNG.
#[derive(Debug, Deserialize)]
struct ManifestEntry {
    map: String,
    size: usize,
}

/// The maps of a PDF request: the body is their PNGs end to end and the manifest (JSON, an
/// array of `{ map, size }` in the same order) says whose each is and how long.
fn split_manifest<'a>(body: &'a [u8], manifest: &str) -> Result<Vec<(&'a [u8], String)>, String> {
    let entries: Vec<ManifestEntry> =
        serde_json::from_str(manifest).map_err(|e| format!("bad manifest header: {e}"))?;
    let total = entries
        .iter()
        .try_fold(0usize, |n, e| n.checked_add(e.size))
        .ok_or("the sizes don't add up to the body")?;
    if total != body.len() {
        return Err("the sizes don't add up to the body".into());
    }
    let mut at = 0;
    Ok(entries
        .into_iter()
        .map(|e| {
            let png = &body[at..at + e.size];
            at += e.size;
            (png, e.map)
        })
        .collect())
}

/// Lays each map out from the document on the PDF page it falls on, counting the pages the
/// keys before it ran on to; a map that isn't there is an error.
fn sheets_of(
    parts: Vec<(&[u8], String)>,
    sheet: impl Fn(&str, usize) -> Option<Sheet>,
) -> Result<Vec<(&[u8], Sheet)>, String> {
    let mut number = 1;
    parts
        .into_iter()
        .map(|(png, map)| {
            let s = sheet(&map, number).ok_or_else(|| format!("there is no map at {map}"))?;
            number += s.pages();
            Ok((png, s))
        })
        .collect()
}

/// The masks of the keys' icons, by path as written, and the paths that couldn't be used:
/// missing, refused, or relative in a campaign with no file. Each file is read once.
pub(crate) fn load_icons(wanted: Vec<(String, Option<PathBuf>)>) -> (Icons, Vec<String>) {
    let mut read = HashMap::new();
    let mut icons = Icons::new();
    let mut unused = BTreeSet::new();
    for (written, on_disk) in wanted {
        let mask = on_disk.and_then(|path| {
            read.entry(path)
                .or_insert_with_key(|path| icon::mask_file(path).ok())
                .clone()
        });
        match mask {
            Some(mask) => {
                icons.insert(written, mask);
            }
            None => {
                unused.insert(written);
            }
        }
    }
    (icons, unused.into_iter().collect())
}

/// The maps' PNGs and the path to write to, from a PDF request.
fn read_request<'a>(
    request: &'a tauri::ipc::Request<'_>,
) -> Result<(Vec<Part<'a>>, PathBuf), String> {
    let tauri::ipc::InvokeBody::Raw(body) = request.body() else {
        return Err("expected the PNGs as raw bytes".into());
    };
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| format!("missing {name} header"))
    };
    let parts = split_manifest(body, &percent_decode(header("manifest")?)?)?;
    Ok((parts, PathBuf::from(percent_decode(header("path")?)?)))
}

/// Builds the PDF from the request's maps (see [`split_manifest`]), each laid out from the
/// document with its key, and writes it to the path in the `path` header (percent-encoded).
/// The webview only draws the PNGs; the page is Rust's. Returns the key icons that couldn't
/// be used: their places are printed with their numbers.
#[tauri::command]
pub fn export_write_pdf(
    request: tauri::ipc::Request<'_>,
    document: tauri::State<'_, DocumentHost>,
) -> Result<Vec<String>, String> {
    let (parts, path) = read_request(&request)?;
    let wanted = parts.iter().flat_map(|(_, map)| document.key_icons(map));
    let (icons, unused) = load_icons(wanted.collect());
    let laid = sheets_of(parts, |map, number| {
        document.sheet_with(map, &icons, number)
    })?;
    let sheets: Vec<(Option<&[u8]>, &Sheet)> =
        laid.iter().map(|(png, s)| (Some(*png), s)).collect();
    let pdf = build_pdf(&sheets)?;
    write_file(&path, "pdf", &pdf)?;
    Ok(unused)
}

/// A PDF page to build: its map's PNG, if it has one, and its sheet.
type PdfPage<'a> = (Option<&'a [u8]>, &'a Sheet);

/// A map's PNG and its path, as the webview sent them.
type Part<'a> = (&'a [u8], String);

/// A page whose key didn't all fit.
#[derive(Debug, PartialEq, Serialize)]
pub struct ShortKey {
    page: String,
    /// How many places aren't printed.
    places: usize,
    /// The map is alone on its page, so no key has room.
    alone: bool,
}

/// What the webview tells of a booklet's export.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookletReport {
    pages: usize,
    unused_icons: Vec<String>,
    /// The names of the maps on no page.
    unprinted: Vec<String>,
    short_keys: Vec<ShortKey>,
}

/// Each page with its map's PNG, by the map's path; a page whose map wasn't drawn is an error.
fn booklet_sheets<'a>(
    pages: &'a [BookletPage],
    parts: &[(&'a [u8], String)],
) -> Result<Vec<PdfPage<'a>>, String> {
    pages
        .iter()
        .map(|page| {
            let png = match &page.map {
                Some(map) => Some(
                    parts
                        .iter()
                        .find(|(_, path)| path == map)
                        .map(|(png, _)| *png)
                        .ok_or_else(|| format!("{} has no drawing of its map", page.name))?,
                ),
                None => None,
            };
            Ok((png, &page.sheet))
        })
        .collect()
}

fn short_keys(pages: &[BookletPage]) -> Vec<ShortKey> {
    pages
        .iter()
        .filter(|p| p.left_out > 0)
        .map(|p| ShortKey {
            page: p.name.clone(),
            places: p.left_out,
            alone: p.alone,
        })
        .collect()
}

/// Builds the booklet's PDF, one PDF page to a page in `pages` order, and writes it to the path
/// in the `path` header. The request is [`export_write_pdf`]'s, with the PNGs of the maps that
/// are on pages.
#[tauri::command]
pub fn export_write_booklet(
    request: tauri::ipc::Request<'_>,
    document: tauri::State<'_, DocumentHost>,
) -> Result<BookletReport, String> {
    let (parts, path) = read_request(&request)?;
    let wanted = parts.iter().flat_map(|(_, map)| document.key_icons(map));
    let (icons, unused_icons) = load_icons(wanted.collect());
    let (pages, unprinted) = document.booklet(&icons);
    let pdf = build_pdf(&booklet_sheets(&pages, &parts)?)?;
    write_file(&path, "pdf", &pdf)?;
    Ok(BookletReport {
        pages: pages.len(),
        unused_icons,
        unprinted,
        short_keys: short_keys(&pages),
    })
}

/// A map's place on its page, for the webview to size its drawing by: the page and the map's
/// rectangle in points from the page's top-left, and the map's size in pixels at 300 dpi.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetSize {
    page_pt: Size,
    map_pt: Region,
    map_px: Size,
    /// The resolution `map_px` is for: `PRINT_DPI`.
    dpi: f64,
}

#[derive(Debug, Serialize)]
struct Size {
    w: f64,
    h: f64,
}

#[derive(Debug, Serialize)]
struct Region {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl From<&Sheet> for SheetSize {
    fn from(s: &Sheet) -> Self {
        Self {
            page_pt: Size {
                w: s.page.0,
                h: s.page.1,
            },
            map_pt: Region {
                x: s.map.x,
                y: s.map.y,
                w: s.map.w,
                h: s.map.h,
            },
            map_px: Size {
                w: f64::from(s.map_px.0),
                h: f64::from(s.map_px.1),
            },
            dpi: PRINT_DPI,
        }
    }
}

/// How big to draw the map at `map` for an export: its place on the campaign's page.
#[tauri::command]
pub fn export_sheet(
    map: String,
    document: tauri::State<'_, DocumentHost>,
) -> Result<SheetSize, String> {
    document
        .sheet(&map)
        .map(|s| SheetSize::from(&s))
        .ok_or_else(|| format!("there is no map at {map}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_name_gets_the_extension_and_an_extension_is_kept() {
        assert_eq!(
            with_ext(PathBuf::from("/x/map"), "png"),
            PathBuf::from("/x/map.png")
        );
        assert_eq!(
            with_ext(PathBuf::from("/x/map"), "pdf"),
            PathBuf::from("/x/map.pdf")
        );
        assert_eq!(
            with_ext(PathBuf::from("/x/map.png"), "png"),
            PathBuf::from("/x/map.png")
        );
        assert_eq!(
            with_ext(PathBuf::from("/x/a.b"), "png"),
            PathBuf::from("/x/a.b")
        );
        assert_eq!(format_info("pdf").unwrap().0, "pdf");
        assert!(format_info("exr").is_err());
    }

    #[test]
    fn percent_decoding_restores_paths_with_spaces_and_unicode() {
        assert_eq!(
            percent_decode("%2FUsers%2Fg%2FMy%20Maps%2Fk%C3%A4rte.png").unwrap(),
            "/Users/g/My Maps/kärte.png"
        );
        assert!(percent_decode("%2").is_err());
        assert!(percent_decode("%zz").is_err());
    }

    #[test]
    fn write_file_writes_the_bytes_and_reports_failures() {
        let dir = std::env::temp_dir().join(format!("mt-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let written = write_file(&dir.join("map"), "png", &[1, 2, 3]).unwrap();
        assert_eq!(written, dir.join("map.png"));
        assert_eq!(std::fs::read(&written).unwrap(), vec![1, 2, 3]);
        assert!(write_file(&dir.join("missing").join("x.png"), "png", &[1]).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_manifest_splits_the_body_into_its_maps() {
        let body = b"aaabbbbb";
        let parts = split_manifest(
            body,
            r#"[{"map":"/maps/fen","size":3},{"map":"/maps/orlo","size":5}]"#,
        )
        .unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0], (&b"aaa"[..], "/maps/fen".to_string()));
        assert_eq!(parts[1], (&b"bbbbb"[..], "/maps/orlo".to_string()));
        // the sizes must add up to the body exactly
        assert!(split_manifest(body, r#"[{"map":"/m","size":3}]"#).is_err());
        assert!(split_manifest(body, r#"[{"map":"/m","size":9}]"#).is_err());
        assert!(split_manifest(
            body,
            r#"[{"map":"/m","size":18446744073709551615},{"map":"/n","size":9}]"#
        )
        .is_err());
        // nonsense is an error, and an empty manifest is an empty body
        assert!(split_manifest(body, "not json").is_err());
        assert!(split_manifest(body, r#"[{"map":"/m"}]"#).is_err());
        assert!(split_manifest(b"", "[]").unwrap().is_empty());
    }

    #[test]
    fn a_map_missing_from_the_document_is_an_error() {
        use map_and_territory_model::print::{lay_out, MapLayout, PageSpec};
        let there = |map: &str, _| {
            (map == "/maps/fen")
                .then(|| lay_out(PageSpec::default(), 1.6, MapLayout::default(), None))
        };
        let ok = sheets_of(vec![(&b"a"[..], "/maps/fen".into())], there).unwrap();
        assert_eq!(ok.len(), 1);
        let err = sheets_of(vec![(&b"a"[..], "/maps/gone".into())], there).unwrap_err();
        assert!(err.contains("/maps/gone"), "{err}");
    }

    #[test]
    fn each_map_is_laid_out_on_the_page_after_the_ones_before_it_ran_to() {
        use map_and_territory_model::locations::{Key, KeyEntry};
        use map_and_territory_model::print::{lay_out, MapLayout, PageSpec};
        let entry = |n| KeyEntry {
            number: Some(n),
            name: format!("Place {n}"),
            category: "Landmark".into(),
            at: None,
            description: "Held by the Vane since the flood (they say).".into(),
            icon: None,
            hidden: false,
        };
        let long = Key {
            map: "Fen".into(),
            entries: (1..=60).map(entry).collect(),
        };
        let seen = std::cell::RefCell::new(Vec::new());
        let sheet = |map: &str, number: usize| {
            seen.borrow_mut().push(number);
            let key = (map == "long").then_some(&long);
            Some(lay_out(PageSpec::default(), 1.6, MapLayout::Alone, key))
        };
        let maps = ["long", "short", "short"].map(|m| (&b"a"[..], m.to_string()));
        let laid = sheets_of(maps.to_vec(), sheet).unwrap();
        let first = laid[0].1.pages();
        assert!(first > 2, "the key runs over: {first}");
        assert_eq!(*seen.borrow(), [1, 1 + first, 2 + first]);
    }

    #[test]
    fn icons_load_once_per_path_and_the_unusable_are_named() {
        let dir = std::env::temp_dir().join(format!("mt-export-icons-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let good = dir.join("light.svg");
        std::fs::write(
            &good,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 8"><rect width="4" height="8"/></svg>"#,
        )
        .unwrap();
        let bad = dir.join("notes.svg");
        std::fs::write(&bad, "not a drawing").unwrap();
        let want = |written: &str, path: Option<PathBuf>| (written.to_string(), path);
        let (icons, unused) = load_icons(vec![
            want("light.svg", Some(good.clone())),
            want("./light.svg", Some(good)),
            want("gone.svg", Some(dir.join("gone.svg"))),
            want("gone.svg", Some(dir.join("gone.svg"))),
            want("notes.svg", Some(bad)),
            // relative in a campaign with no file
            want("unsaved.svg", None),
        ]);
        assert_eq!(
            icons.keys().collect::<Vec<_>>(),
            ["./light.svg", "light.svg"]
        );
        assert_eq!(icons["light.svg"], icons["./light.svg"]);
        assert_eq!(unused, ["gone.svg", "notes.svg", "unsaved.svg"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_sheet_size_is_camel_case_json() {
        use map_and_territory_model::print::{lay_out, MapLayout, PageSpec};
        let s = lay_out(PageSpec::default(), 1.6, MapLayout::default(), None);
        let v = serde_json::to_value(SheetSize::from(&s)).unwrap();
        assert_eq!(v["mapPx"]["w"], 1512.0);
        assert_eq!(v["dpi"], PRINT_DPI);
        assert!(v["pagePt"]["w"].as_f64().unwrap() > 419.0);
        assert!(v["mapPt"]["x"].is_number() && v["mapPt"]["h"].is_number());
    }

    fn booklet_fixture() -> rhizome_pom::Document<map_and_territory_model::MapAndTerritory> {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/window/fixtures/booklet.campaign");
        rhizome_pom::Document::open(rhizome_pom::FileStore, path)
            .unwrap()
            .0
    }

    fn png() -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, 1, 1);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[0, 0, 0])
            .unwrap();
        out
    }

    #[test]
    fn a_booklets_pdf_has_a_page_for_each_page_and_blank_ones_hold_no_map() {
        use map_and_territory_model::print::booklet_pages;
        let d = booklet_fixture();
        let pages = booklet_pages(&d, &Icons::new());
        // a spine booklet goes in fours
        assert_eq!(pages.len() % 4, 0);
        assert!(pages[0].map.is_none(), "the cover is blank");
        let png = png();
        let parts: Vec<(&[u8], String)> = pages
            .iter()
            .filter_map(|p| p.map.clone())
            .map(|map| (png.as_slice(), map))
            .collect();
        let sheets = booklet_sheets(&pages, &parts).unwrap();
        let maps = sheets.iter().filter(|(png, _)| png.is_some()).count();
        assert_eq!(maps, parts.len());
        assert!(maps > 0 && maps < pages.len());
        let pdf = build_pdf(&sheets).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains(&format!("/Count {}", pages.len())));
        assert_eq!(text.matches("/Im0 Do").count(), maps);

        let err = booklet_sheets(&pages, &parts[1..]).unwrap_err();
        assert!(err.contains("has no drawing"), "{err}");
    }
}
