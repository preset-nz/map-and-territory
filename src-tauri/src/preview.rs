//! Booklet mode's native half (epic 32 story 5): a page of the booklet as it prints, for the
//! window to draw. The layout is the model crate's `print::page_sheet`, the one the PDF is
//! built from, with the key's icons and characters treated as the PDF treats them; the webview
//! places what it is given and works out no position of its own.

use map_and_territory_model::print::{BookletPage, Icons, Rect, Rgb, PRINT_DPI};
use serde::Serialize;

use crate::document::DocumentHost;
use crate::export::load_icons;
use crate::pdf::{printed, BORDER_PT};

/// A rectangle in points from the page's top-left.
#[derive(Debug, Serialize)]
pub struct Area {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl From<Rect> for Area {
    fn from(r: Rect) -> Self {
        Self {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
        }
    }
}

/// One line of the key: its left edge and baseline.
#[derive(Debug, Serialize)]
pub struct Line {
    x: f64,
    y: f64,
    size: f64,
    bold: bool,
    grey: bool,
    text: String,
}

/// An icon of the key: which of the preview's masks, and where.
#[derive(Debug, Serialize)]
pub struct PlacedIcon {
    icon: usize,
    rect: Area,
}

#[derive(Debug, Serialize)]
pub struct Colours {
    ground: Rgb,
    ink: Rgb,
    grey: Rgb,
}

/// A booklet's page as it prints, trimmed: a bleed is cut off, so nothing of it is here.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PagePreview {
    name: String,
    /// From 1; odd is a right-hand page.
    number: usize,
    of: usize,
    /// The page's width and height, in points.
    page: (f64, f64),
    /// The map's path; None on a blank page.
    map: Option<String>,
    map_rect: Area,
    /// The map's size in pixels at `dpi`: it is never drawn larger than it prints.
    map_px: (u32, u32),
    dpi: f64,
    /// The width of the rule inside the map's rectangle, in points; 0 where none is printed.
    rule: f64,
    inks: Colours,
    lines: Vec<Line>,
    icons: Vec<PlacedIcon>,
    /// The icons' masks, as PNGs: black, the shape in the alpha.
    masks: Vec<Vec<u8>>,
    /// How many of the key's places don't fit on the page.
    left_out: usize,
}

impl PagePreview {
    fn of(page: BookletPage) -> Result<Self, String> {
        let BookletPage {
            name,
            number,
            of,
            map,
            sheet,
            left_out,
            ..
        } = page;
        let rule = if map.is_some() && !sheet.bled {
            BORDER_PT
        } else {
            0.0
        };
        // a booklet's page never runs on: what key it has is on it
        let key = sheet.key.iter().filter(|p| p.on_map_page);
        Ok(Self {
            name,
            number,
            of,
            page: sheet.page,
            map,
            map_rect: sheet.map.into(),
            map_px: sheet.map_px,
            dpi: PRINT_DPI,
            rule,
            inks: Colours {
                ground: sheet.inks.ground,
                ink: sheet.inks.ink,
                grey: sheet.inks.grey,
            },
            lines: key
                .clone()
                .flat_map(|p| &p.runs)
                .map(|r| Line {
                    x: r.x,
                    y: r.y,
                    size: r.size,
                    bold: r.bold,
                    grey: r.grey,
                    text: printed(&r.text),
                })
                .collect(),
            icons: key
                .flat_map(|p| &p.icons)
                .map(|i| PlacedIcon {
                    icon: i.icon,
                    rect: i.rect.into(),
                })
                .collect(),
            masks: sheet
                .icons
                .iter()
                .map(|m| m.to_png())
                .collect::<Result<_, _>>()?,
            left_out,
        })
    }
}

/// The page at `page` as it prints, or None when there is no page there. Reads the document
/// and the key's icon files; changes nothing. Off the main thread, as it is asked after edits.
#[tauri::command(async)]
pub fn booklet_page(
    page: String,
    document: tauri::State<'_, DocumentHost>,
) -> Result<Option<PagePreview>, String> {
    preview(&document, &page)
}

fn preview(document: &DocumentHost, page: &str) -> Result<Option<PagePreview>, String> {
    // once for whose key it is, then again with that key's icons
    let Some(bare) = document.booklet_page(page, &Icons::new()) else {
        return Ok(None);
    };
    let wanted = bare.map.as_deref().map(|m| document.key_icons(m));
    let (icons, _) = load_icons(wanted.unwrap_or_default());
    document
        .booklet_page(page, &icons)
        .map(PagePreview::of)
        .transpose()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use map_and_territory_model::print::Sheet;
    use map_and_territory_model::MapAndTerritory;
    use preset_app_kit::{Document as _, History as _};
    use rhizome_pom::Pom;
    use serde_json::json;
    use tauri::test::mock_app;

    use super::*;
    use crate::pdf::build_pdf;

    /// A window-test campaign, open, turned into a booklet when it isn't one.
    fn open(fixture: &str) -> (DocumentHost, rhizome_pom_tauri::PomHost) {
        let (host, transport) = DocumentHost::over(Pom::<MapAndTerritory>::files().unwrap());
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/window/fixtures")
            .join(fixture);
        let app = mock_app();
        host.open(app.handle(), &path).unwrap();
        // already a booklet is an error here, and nothing to do
        let _ = transport
            .host()
            .run("booklet.set", &json!({ "booklet": "spine" }), None);
        (host, transport)
    }

    /// The paths of the booklet's pages, cover first.
    fn pages(transport: &rhizome_pom_tauri::PomHost) -> Vec<String> {
        let view = transport.host().view();
        let order = view
            .rows
            .iter()
            .find(|r| r.path.to_string() == "/pages")
            .and_then(|r| r.orders.get("pages"))
            .unwrap();
        order
            .iter()
            .map(|id| {
                let row = view.rows.iter().find(|r| &r.id == id).unwrap();
                row.path.to_string()
            })
            .collect()
    }

    fn one_px() -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, 1, 1);
        enc.set_color(png::ColorType::Rgb);
        enc.write_header()
            .unwrap()
            .write_image_data(&[1, 2, 3])
            .unwrap();
        out
    }

    /// The sheet the export lays `page` out on, with its icons, and its PDF as text.
    fn exported(host: &DocumentHost, page: &str) -> (Sheet, String) {
        let bare = host.booklet_page(page, &Icons::new()).unwrap();
        let wanted = bare.map.as_deref().map(|m| host.key_icons(m));
        let (icons, _) = load_icons(wanted.unwrap_or_default());
        let page = host.booklet_page(page, &icons).unwrap();
        let png = one_px();
        let pdf = build_pdf(&[(page.map.is_some().then_some(&png[..]), &page.sheet)]).unwrap();
        (page.sheet, String::from_utf8_lossy(&pdf).into_owned())
    }

    /// Every line of the PDF's text: font, size, x, y from the top, and the literal.
    fn pdf_lines(pdf: &str, page_h: f64) -> Vec<(bool, f64, f64, f64, String)> {
        pdf.lines()
            .filter_map(|l| l.strip_prefix("BT /")?.strip_suffix(" Tj ET"))
            .map(|l| {
                let (head, literal) = l.split_once(" Td ").unwrap();
                let p: Vec<&str> = head.split(' ').collect();
                let num = |i: usize| p[i].parse::<f64>().unwrap();
                (
                    p[0] == "F2",
                    num(1),
                    num(3),
                    page_h - num(4),
                    literal.to_string(),
                )
            })
            .collect()
    }

    fn close(a: f64, b: f64) -> bool {
        // the PDF writes three decimals
        (a - b).abs() < 0.001
    }

    /// What the window is given is what the PDF writes, on every page of two booklets: each
    /// line at its place, each icon and the map at theirs.
    #[test]
    fn a_previewed_page_says_what_its_pdf_page_does() {
        let (mut lines, mut icons, mut maps, mut blanks) = (0, 0, 0, 0);
        for fixture in ["booklet.campaign", "the-beach.campaign"] {
            let (host, transport) = open(fixture);
            let paths = pages(&transport);
            for (i, path) in paths.iter().enumerate() {
                let shown = preview(&host, path).unwrap().unwrap();
                let (sheet, pdf) = exported(&host, path);
                assert_eq!((shown.number, shown.of), (i + 1, paths.len()));
                assert_eq!(shown.page, sheet.page);
                let h = shown.page.1;

                let want = pdf_lines(&pdf, h);
                assert_eq!(shown.lines.len(), want.len(), "{fixture} {path}");
                for (l, (bold, size, x, y, literal)) in shown.lines.iter().zip(want) {
                    assert_eq!(l.bold, bold);
                    assert!(
                        close(l.size, size) && close(l.x, x) && close(l.y, y),
                        "{l:?}"
                    );
                    let ascii = l.text.chars().all(|c| c.is_ascii() && !"()\\".contains(c));
                    if ascii {
                        assert_eq!(format!("({})", l.text), literal);
                    }
                    lines += 1;
                }

                // every image placed: the map, then the key's icons
                let placed: Vec<[f64; 4]> = pdf
                    .split("q\n")
                    .skip(1)
                    .filter_map(|block| {
                        let p: Vec<&str> = block.lines().next()?.split(' ').collect();
                        (p.len() == 7 && p[6] == "cm").then(|| {
                            let n = |i: usize| p[i].parse::<f64>().unwrap();
                            [n(4), h - n(5) - n(3), n(0), n(3)]
                        })
                    })
                    .collect();
                let mut rects = Vec::new();
                if shown.map.is_some() {
                    rects.push(&shown.map_rect);
                    maps += 1;
                } else {
                    blanks += 1;
                }
                rects.extend(shown.icons.iter().map(|i| &i.rect));
                icons += shown.icons.len();
                assert_eq!(placed.len(), rects.len(), "{fixture} {path}");
                for (r, p) in rects.iter().zip(placed) {
                    let got = [r.x, r.y, r.w, r.h];
                    assert!(
                        got.iter().zip(p).all(|(a, b)| (a - b).abs() < 0.002),
                        "{r:?} {p:?}"
                    );
                }
                assert_eq!(
                    shown.rule > 0.0,
                    pdf.contains(" re S\n"),
                    "{fixture} {path}"
                );
                assert!(shown.icons.iter().all(|i| i.icon < shown.masks.len()));
            }
        }
        // the fixtures hold each thing compared
        assert!(
            lines > 0 && icons > 0 && maps > 0 && blanks > 0,
            "{lines} {icons} {maps} {blanks}"
        );
    }

    #[test]
    fn a_preview_changes_neither_the_document_nor_its_history() {
        let (host, transport) = open("booklet.campaign");
        let before = (host.undo_labels(), host.redo_labels(), host.is_unsaved());
        for path in pages(&transport) {
            preview(&host, &path).unwrap();
        }
        assert_eq!(
            (host.undo_labels(), host.redo_labels(), host.is_unsaved()),
            before
        );
    }

    #[test]
    fn there_is_no_preview_of_a_page_that_isnt_there() {
        let (host, _) = open("booklet.campaign");
        assert!(preview(&host, "/pages/nowhere").unwrap().is_none());
        assert!(preview(&host, "/maps/map").unwrap().is_none());
    }
}
