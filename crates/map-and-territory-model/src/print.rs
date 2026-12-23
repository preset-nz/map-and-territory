//! The printed page, laid out once (epic 33 story 3): where a map sits on the campaign's page
//! and where each line of its key goes. The PDF draws from a [`Sheet`] today and Booklet mode
//! will (epic 32 story 5), so the window and the print never lay a page out twice.
//!
//! Everything a [`Sheet`] holds is in points from the page's top-left, except the map's pixel
//! size. A booklet's page is [`page_sheet`] (epic 32 story 6): it never runs on to a second
//! one, so what of its key doesn't fit is left out and counted. [`lay_out`] is pure; [`sheet`] reads the page, the map's shape, its layout and its key
//! from the document and calls it. Neither reads a file: a place's icon (epic 39) comes in
//! as its mask ([`Icons`]), through [`lay_out_with`] or [`sheet_with`].

use std::collections::BTreeMap;

use rhizome_core::{Node, Tree, Value};
use rhizome_pom::Document;

use super::booklet;
use super::icon::Mask;
use super::kinds::{
    DEFAULT_ASPECT, DEFAULT_PAGE_MARGIN_MM, DEFAULT_PAGE_ORIENTATION, DEFAULT_PAGE_SIZE,
    TRIMMED_ASPECTS,
};
use super::locations::{self, Key, KeyEntry};
use super::palette::palette_of;
use super::views;
use super::{MapAndTerritory, CAMPAIGN};

type Doc = Document<MapAndTerritory>;

const MM_PER_INCH: f64 = 25.4;
const POINTS_PER_INCH: f64 = 72.0;
/// The resolution a map is drawn at for print.
pub const PRINT_DPI: f64 = 300.0;

/// Millimetres to PDF points, not rounded.
pub fn mm_to_pt(mm: f64) -> f64 {
    mm / MM_PER_INCH * POINTS_PER_INCH
}

/// Millimetres to whole pixels at [`PRINT_DPI`].
fn mm_to_px(mm: f64) -> f64 {
    (mm / MM_PER_INCH * PRINT_DPI).round()
}

/// How a map's page is laid out (epic 32, from Georg's sketch): where the map sits and where
/// its key goes. The map keeps its own shape; the layout gives it its place and size, and the
/// key fills the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapLayout {
    /// The map at the top, the key under it in this many columns (1 to 3).
    Top(usize),
    /// The key at the top, the map at the foot.
    Bottom,
    /// The map alone, as large as the page allows; the key on pages of its own.
    Alone,
    /// The map down the page's outer side, the key beside it (epic 40).
    Outer,
    /// The map down the page's inner side, the key beside it.
    Inner,
    /// The map as a band across the top of the page, the key under it.
    Band,
}

impl Default for MapLayout {
    fn default() -> Self {
        Self::Top(1)
    }
}

impl MapLayout {
    /// The map's `layout` value, or None for a name this doesn't know. `key-after` was
    /// story 1's name for the map alone; files from then still say it.
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "map-top" => Self::Top(1),
            "map-top-2col" => Self::Top(2),
            "map-top-3col" => Self::Top(3),
            "map-bottom" => Self::Bottom,
            "map-full" | "key-after" => Self::Alone,
            "map-outer" => Self::Outer,
            "map-inner" => Self::Inner,
            "map-band" => Self::Band,
            _ => return None,
        })
    }

    /// The `layout` value that names this layout; one of `MAP_LAYOUTS`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Top(2) => "map-top-2col",
            Self::Top(n) if n >= 3 => "map-top-3col",
            Self::Top(_) => "map-top",
            Self::Bottom => "map-bottom",
            Self::Alone => "map-full",
            Self::Outer => "map-outer",
            Self::Inner => "map-inner",
            Self::Band => "map-band",
        }
    }

    /// The layout as a right page would set it, for a map on PDF page `number` (from 1): odd
    /// pages are right ones, and on an even, left one the outer side is where a right page's
    /// inner side is.
    pub fn on_page(self, number: usize) -> Self {
        match self {
            Self::Outer if number.is_multiple_of(2) => Self::Inner,
            Self::Inner if number.is_multiple_of(2) => Self::Outer,
            other => other,
        }
    }

    fn align(self) -> Align {
        match self {
            Self::Top(_) | Self::Outer | Self::Inner | Self::Band => Align::Top,
            Self::Bottom => Align::Bottom,
            Self::Alone => Align::Centre,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Align {
    Top,
    Bottom,
    Centre,
}

/// The paper sizes the campaign offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageSize {
    A5,
    A4,
}

impl PageSize {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "a5" => Some(Self::A5),
            "a4" => Some(Self::A4),
            _ => None,
        }
    }

    /// Portrait width and height in mm.
    fn mm(self) -> (f64, f64) {
        match self {
            Self::A5 => (148.0, 210.0),
            Self::A4 => (210.0, 297.0),
        }
    }
}

/// The campaign's page: its paper, which way up, and the white border around the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSpec {
    pub size: PageSize,
    pub landscape: bool,
    /// On all four sides, in mm.
    pub margin_mm: f64,
    /// Whether the PDF's pages carry [`BLEED_MM`] all round, to be trimmed off.
    pub bleed: bool,
}

impl Default for PageSpec {
    fn default() -> Self {
        Self {
            size: PageSize::parse(DEFAULT_PAGE_SIZE).unwrap_or(PageSize::A5),
            landscape: DEFAULT_PAGE_ORIENTATION == "landscape",
            margin_mm: DEFAULT_PAGE_MARGIN_MM,
            bleed: false,
        }
    }
}

impl PageSpec {
    /// The page in mm, width then height, turned for landscape.
    pub fn page_mm(&self) -> (f64, f64) {
        let (w, h) = self.size.mm();
        if self.landscape {
            (h, w)
        } else {
            (w, h)
        }
    }

    /// The margin as laid out: not negative, and not more than half the shorter side.
    fn margin_mm_clamped(&self) -> f64 {
        let (w, h) = self.page_mm();
        self.margin_mm.clamp(0.0, w.min(h) / 2.0)
    }

    /// The page from the campaign node; the defaults for anything missing or unrecognised.
    pub fn read(d: &Doc) -> Self {
        let mut page = Self::default();
        let Some(campaign) = d.tree().at(CAMPAIGN) else {
            return page;
        };
        if let Some(Value::Choice(c)) = campaign.value("pageSize") {
            page.size = PageSize::parse(&c).unwrap_or(page.size);
        }
        if let Some(Value::Choice(c)) = campaign.value("pageOrientation") {
            page.landscape = c == "landscape";
        }
        if let Some(Value::Float(m)) = campaign.value("pageMargin") {
            if m.is_finite() {
                page.margin_mm = m;
            }
        }
        if let Some(Value::Bool(b)) = campaign.value("bleed") {
            page.bleed = b;
        }
        page
    }
}

/// The bleed round a PDF page that has one, on every page size.
const BLEED_MM: f64 = 3.0;

/// A rectangle in points from the page's top-left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// One line of the key, set at a baseline.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The left edge, in points.
    pub x: f64,
    /// The baseline, in points from the page's top.
    pub y: f64,
    pub size: f64,
    pub bold: bool,
    /// Set in grey, for the hex's name and the category after a place's name.
    pub grey: bool,
    pub text: String,
}

/// The masks of the key's icons that could be read, by path as written. A place whose path
/// isn't here prints its number.
pub type Icons = BTreeMap<String, Mask>;

/// An icon in the key: which of the sheet's [`Sheet::icons`], and where.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconAt {
    pub icon: usize,
    pub rect: Rect,
}

/// One page of the key.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyPage {
    /// Shares the map's page; only ever the first.
    pub on_map_page: bool,
    pub runs: Vec<Run>,
    /// Icons standing where their places' numbers would.
    pub icons: Vec<IconAt>,
}

/// The two shapes made to be trimmed (epic 40).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    /// `18:5`: a strip down a page's side, or a band across it.
    Long,
    /// `77:108`: a whole page.
    Page,
}

/// The shape of a map as a layout needs it: its width over height, and which cut it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    pub ratio: f64,
    pub cut: Option<Cut>,
}

/// A width over height alone: a shape that is never bled.
impl From<f64> for Shape {
    fn from(ratio: f64) -> Self {
        Self { ratio, cut: None }
    }
}

impl Shape {
    /// The shape of a map's paper layer.
    pub fn of(paper: Option<&Node<'_>>) -> Self {
        let cut = match paper_choice(paper, "aspect").as_deref() {
            Some("18:5") => Some(Cut::Long),
            Some("77:108") => Some(Cut::Page),
            _ => None,
        };
        let (w, h) = drawn(paper);
        Self {
            ratio: f64::from(w) / f64::from(h),
            cut,
        }
    }

    /// Whether `layout` runs a map of this shape off the edges of `page`: a Long one standing
    /// in a side layout or lying in a band, a Page one alone on a page turned the same way.
    fn bleeds(self, layout: MapLayout, page: PageSpec) -> bool {
        let wide = self.ratio >= 1.0;
        match (self.cut, layout) {
            (Some(Cut::Long), MapLayout::Outer | MapLayout::Inner) => !wide,
            (Some(Cut::Long), MapLayout::Band) => wide,
            (Some(Cut::Page), MapLayout::Alone) => wide == page.landscape,
            _ => false,
        }
    }
}

/// A colour as red, green and blue, each 0 to 1.
pub type Rgb = [f64; 3];

/// The colours of a printed page: its ground, the ink of its key and the faded ink.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inks {
    pub ground: Rgb,
    pub ink: Rgb,
    pub grey: Rgb,
}

/// Black on white.
impl Default for Inks {
    fn default() -> Self {
        Self {
            ground: [1.0; 3],
            ink: [0.0; 3],
            grey: [0.4; 3],
        }
    }
}

/// How much of the ink the grey parts keep over the ground.
const FADE: f64 = 0.6;
/// The least contrast (WCAG's ratio) the key's ink has against its ground.
const INK_CONTRAST: f64 = 4.5;
/// The least the faded ink has; under this the grey parts are set in the full ink.
const GREY_CONTRAST: f64 = 3.0;

/// A colour over an opaque ground, by its alpha.
fn over(c: [f64; 4], ground: Rgb) -> Rgb {
    let a = c[3].clamp(0.0, 1.0);
    [0, 1, 2].map(|i| c[i] * a + ground[i] * (1.0 - a))
}

/// WCAG's contrast ratio between two colours, 1 to 21.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let luminance = |c: Rgb| {
        let [r, g, b] = c.map(|v| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

impl Inks {
    /// The key's colours on `paper` in `ink`. An ink too close to the paper to read gives way
    /// to black or white, whichever stands out more.
    pub fn of(paper: [f64; 4], ink: [f64; 4]) -> Self {
        let ground = over(paper, [1.0; 3]);
        let mut ink = over(ink, ground);
        if contrast(ink, ground) < INK_CONTRAST {
            let (black, white) = ([0.0; 3], [1.0; 3]);
            ink = if contrast(black, ground) >= contrast(white, ground) {
                black
            } else {
                white
            };
        }
        let faded = over([ink[0], ink[1], ink[2], FADE], ground);
        let grey = if contrast(faded, ground) < GREY_CONTRAST {
            ink
        } else {
            faded
        };
        Self { ground, ink, grey }
    }
}

/// The grid line a map has with no setting to say one: the renderer's `DefaultPalette`.
const DEFAULT_GRID_LINE: [f64; 4] = [0.2, 0.2, 0.2, 1.0];

/// The grid's ink on a map: its setting's grid line while the grid follows the setting, else
/// the grid's own colour. The one place it is worked out: the key prints in it, and the window
/// draws furniture and hatching in it (`derived.rs`).
pub fn grid_ink(tree: &Tree, map: &Node<'_>) -> [f64; 4] {
    let grid = views::anchor(map, "hexgrid");
    let value = |key: &str| grid.as_ref().and_then(|g| g.value(key));
    let colour = |v: Option<Value>| match v {
        Some(Value::Colour(c)) => Some(c),
        _ => None,
    };
    if matches!(value("usePaletteColor"), Some(Value::Bool(false))) {
        colour(value("color")).unwrap_or([0.0, 0.0, 0.0, 1.0])
    } else {
        colour(palette_of(tree, map).and_then(|p| p.value("gridLine"))).unwrap_or(DEFAULT_GRID_LINE)
    }
}

/// A map's page ground and inks, from its paper's colour and its grid's ink.
fn inks_of(tree: &Tree, map: &Node<'_>) -> Inks {
    let paper = match paper_of(map).and_then(|p| p.value("color")) {
        Some(Value::Colour(c)) => c,
        _ => [1.0; 4],
    };
    Inks::of(paper, grid_ink(tree, map))
}

/// A map on its page, with its key.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// The page's width and height, in points.
    pub page: (f64, f64),
    /// Where the map sits, in points.
    pub map: Rect,
    /// The map's size in pixels at [`PRINT_DPI`].
    pub map_px: (u32, u32),
    /// The key's pages in order; none when no place prints.
    pub key: Vec<KeyPage>,
    /// The masks the key's pages draw, each once.
    pub icons: Vec<Mask>,
    /// The colours of its pages.
    pub inks: Inks,
    /// The map runs off the page's edges, so it has no rule round it.
    pub bled: bool,
    /// How far the PDF's pages run past the trim on all four sides, in points; 0 with no bleed.
    pub bleed: f64,
}

impl Sheet {
    /// How many PDF pages it takes: the map's and those its key runs on to.
    pub fn pages(&self) -> usize {
        1 + self.key.iter().filter(|p| !p.on_map_page).count()
    }
}

// The key's sizes, in points.
const KEY_TITLE: f64 = 16.0;
const KEY_NAME: f64 = 11.0;
const KEY_TEXT: f64 = 9.5;
/// Space above each place, in points.
const KEY_GAP: f64 = 7.0;
/// Space between the map and its key, in points.
const UNDER_MAP: f64 = 14.0;
/// Space between key columns, in points.
const COLUMN_GAP: f64 = 14.0;
/// The share of the page's width (a side layout) or height (a band) a map has inside the
/// margins: what a bled Long map shows on A5.
const BESIDE_SHARE: f64 = 0.385;
/// The narrowest a key column is beside a map, in mm, and the most columns.
const MIN_COLUMN_MM: f64 = 55.0;
const MAX_COLUMNS: usize = 3;
/// Space under the heading, as a share of its size.
const TITLE_GAP: f64 = 0.8;
/// A name's line is its size plus this share of it, for descenders.
const NAME_LEAD: f64 = 0.25;
/// A line of description is this many times its size.
const TEXT_LINE: f64 = 1.3;
/// A category set under a narrow column's name drops this many times its size.
const CATEGORY_DROP: f64 = 1.2;
/// Space between a name and its category, as a share of the name's size.
const NAME_TO_CATEGORY: f64 = 0.6;
/// Helvetica's capitals stand this share of the size above the baseline.
const CAP_HEIGHT: f64 = 0.72;
/// Space kept between the widest icon and the name, in points.
const ICON_CLEAR: f64 = 4.0;
/// Helvetica Bold sets about a tenth wider than the width estimate for regular.
const BOLD_WIDTH: f64 = 1.1;

/// About how wide `text` sets in Helvetica at `size` points: close enough to wrap by.
pub fn text_width(text: &str, size: f64) -> f64 {
    let em: f64 = text
        .chars()
        .map(|c| match c {
            'i' | 'j' | 'l' | '.' | ',' | '\'' | '!' | ':' | ';' | '|' | 'I' => 0.24,
            'f' | 't' | 'r' | ' ' | '(' | ')' | '-' => 0.33,
            'm' | 'w' | 'M' | 'W' => 0.85,
            'A'..='Z' => 0.68,
            _ => 0.55,
        })
        .sum();
    em * size
}

/// `text` broken into lines no wider than `width` at `size`, at spaces.
pub fn wrap(text: &str, size: f64, width: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let next = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && text_width(&next, size) > width {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = next;
            }
        }
        lines.push(line);
    }
    lines
}

/// Where the key may go on a page: a rectangle in points from the page's top-left, and the
/// columns it is set in.
#[derive(Debug, Clone, Copy)]
struct Area {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    cols: usize,
}

impl Area {
    fn col_w(&self) -> f64 {
        (self.right - self.left - COLUMN_GAP * (self.cols - 1) as f64) / self.cols as f64
    }
}

/// As many columns as fit in `width` points at [`MIN_COLUMN_MM`] or more.
fn columns_in(width: f64) -> usize {
    let fit = ((width + COLUMN_GAP) / (mm_to_pt(MIN_COLUMN_MM) + COLUMN_GAP)).floor();
    (fit.max(1.0) as usize).min(MAX_COLUMNS)
}

/// Where a place's icon sits: in the number's column, `indent` wide from `x`, against the
/// name's line at `baseline`. It keeps its shape, left-aligned as the numbers are and centred
/// on the capitals, as tall as the capitals plus the line's lead above and below them, and no
/// wider than the column less [`ICON_CLEAR`]. So it never leaves its name's line, and can't be
/// parted from it by a column or a page.
fn icon_rect(mask: &Mask, x: f64, baseline: f64, indent: f64) -> Rect {
    let (mw, mh) = (f64::from(mask.width), f64::from(mask.height));
    let max_w = indent - ICON_CLEAR;
    let max_h = KEY_NAME * (CAP_HEIGHT + 2.0 * NAME_LEAD);
    let scale = (max_w / mw).min(max_h / mh);
    let (w, h) = (mw * scale, mh * scale);
    Rect {
        x,
        y: baseline - KEY_NAME * CAP_HEIGHT / 2.0 - h / 2.0,
        w,
        h,
    }
}

/// The key's pages, the masks they draw and how many places were left out. With `first`, it starts on the map's own page in
/// that area, when the heading and the first place fit there; it runs on to pages of its own,
/// in `full`, filling the columns top to bottom, left to right, before a new page. Empty when
/// no place prints.
///
/// Without `run_on` there is only the map's page: the key ends on the last whole place that
/// fits there, and the rest are left out, all of them when the page has no room for a key.
fn key_pages(
    key: &Key,
    full: Area,
    first: Option<Area>,
    icons: &Icons,
    run_on: bool,
) -> (Vec<KeyPage>, Vec<Mask>, usize) {
    let entries: Vec<&KeyEntry> = key.printable().collect();
    if entries.is_empty() {
        return (Vec::new(), Vec::new(), 0);
    }
    let indent = text_width("000 ", KEY_NAME);
    let body_of = |e: &KeyEntry, col_w: f64| -> Vec<String> {
        wrap(e.description.trim(), KEY_TEXT, col_w - indent)
            .into_iter()
            .filter(|l| !l.is_empty())
            .collect()
    };
    // the hex's name and the category, in grey after the name, under it when the column is too
    // narrow for both
    let tag_of = |e: &KeyEntry| match &e.at {
        None => e.category.clone(),
        Some(at) if e.category.is_empty() => at.clone(),
        Some(at) => format!("{at} · {}", e.category),
    };
    let name_of = |e: &KeyEntry| -> String {
        match e.name.trim() {
            "" => "Untitled".into(),
            name => name.into(),
        }
    };
    // a name or heading too long for its width wraps, so it stays off the map and in the margins
    let names_of = |e: &KeyEntry, col_w: f64| -> Vec<String> {
        wrap(&name_of(e), KEY_NAME, (col_w - indent) / BOLD_WIDTH)
    };
    let after_of = |e: &KeyEntry| {
        indent + text_width(&name_of(e), KEY_NAME) * BOLD_WIDTH + KEY_NAME * NAME_TO_CATEGORY
    };
    // the grey lines under the name; none when the tag fits after it
    let under_of = |e: &KeyEntry, col_w: f64| -> Vec<String> {
        let tag = tag_of(e);
        let one_line = names_of(e, col_w).len() == 1;
        if tag.is_empty() || (one_line && after_of(e) + text_width(&tag, KEY_TEXT) <= col_w) {
            Vec::new()
        } else {
            wrap(&tag, KEY_TEXT, col_w - indent)
        }
    };
    let height_of = |e: &KeyEntry, body: &[String], col_w: f64| {
        let under = match under_of(e, col_w).len() {
            0 => 0.0,
            n => KEY_TEXT * (CATEGORY_DROP + (n - 1) as f64 * TEXT_LINE),
        };
        let more = names_of(e, col_w).len().saturating_sub(1) as f64 * KEY_NAME * TEXT_LINE;
        KEY_GAP
            + KEY_NAME * (1.0 + NAME_LEAD)
            + more
            + under
            + body.len() as f64 * KEY_TEXT * TEXT_LINE
    };
    let title = if key.map.trim().is_empty() {
        "Key".to_string()
    } else {
        format!("Key to {}", key.map.trim())
    };
    let title_of = |a: Area| wrap(&title, KEY_TITLE, (a.right - a.left) / BOLD_WIDTH);
    let first = first.filter(|a| {
        let more = title_of(*a).len().saturating_sub(1) as f64 * KEY_TITLE * TEXT_LINE;
        let heading = KEY_TITLE * (1.0 + TITLE_GAP) + more;
        let body = body_of(entries[0], a.col_w());
        a.top + heading + height_of(entries[0], &body, a.col_w()) <= a.bottom
    });
    let on_map_page = first.is_some();
    if !run_on && !on_map_page {
        return (Vec::new(), Vec::new(), entries.len());
    }
    let total = entries.len();
    let mut printed = 0;

    let mut pages: Vec<KeyPage> = Vec::new();
    let mut runs: Vec<Run> = Vec::new();
    let mut masks: Vec<Mask> = Vec::new();
    let mut placed: Vec<IconAt> = Vec::new();
    let mut area = first.unwrap_or(full);
    let push =
        |runs: &mut Vec<Run>, size: f64, bold: bool, grey: bool, x: f64, y: f64, text: &str| {
            if !text.is_empty() {
                runs.push(Run {
                    x,
                    y,
                    size,
                    bold,
                    grey,
                    text: text.to_string(),
                });
            }
        };
    let mut y = area.top;
    let mut col = 0;
    let mut in_col = 0;
    y += KEY_TITLE;
    for (i, line) in title_of(area).iter().enumerate() {
        if i > 0 {
            y += KEY_TITLE * TEXT_LINE;
        }
        push(&mut runs, KEY_TITLE, true, false, area.left, y, line);
    }
    y += KEY_TITLE * TITLE_GAP;
    // the columns start under the heading on its page
    let mut col_top = y;
    for e in entries {
        let mut body = body_of(e, area.col_w());
        if !run_on && y + height_of(e, &body, area.col_w()) > area.bottom {
            if in_col > 0 && col + 1 < area.cols {
                col += 1;
                in_col = 0;
                y = col_top;
            }
            if y + height_of(e, &body, area.col_w()) > area.bottom {
                break;
            }
        }
        printed += 1;
        if y + height_of(e, &body, area.col_w()) > area.bottom && in_col > 0 {
            col += 1;
            in_col = 0;
            if col == area.cols {
                pages.push(KeyPage {
                    on_map_page: on_map_page && pages.is_empty(),
                    runs: std::mem::take(&mut runs),
                    icons: std::mem::take(&mut placed),
                });
                area = full;
                col = 0;
                col_top = area.top;
                body = body_of(e, area.col_w());
            }
            y = col_top;
        }
        // too tall for a whole column beside the map (a band is short): on to a page of its own
        if in_col == 0
            && on_map_page
            && pages.is_empty()
            && y + height_of(e, &body, area.col_w()) > area.bottom
        {
            pages.push(KeyPage {
                on_map_page: true,
                runs: std::mem::take(&mut runs),
                icons: std::mem::take(&mut placed),
            });
            area = full;
            col = 0;
            col_top = area.top;
            y = col_top;
            body = body_of(e, area.col_w());
        }
        in_col += 1;
        let col_w = area.col_w();
        let x = area.left + col as f64 * (col_w + COLUMN_GAP);
        y += KEY_GAP + KEY_NAME;
        if let Some(mask) = e.icon.as_ref().and_then(|file| icons.get(file)) {
            let icon = masks.iter().position(|m| m == mask).unwrap_or_else(|| {
                masks.push(mask.clone());
                masks.len() - 1
            });
            let rect = icon_rect(mask, x, y, indent);
            placed.push(IconAt { icon, rect });
        } else if let Some(n) = e.number {
            push(&mut runs, KEY_NAME, true, false, x, y, &n.to_string());
        }
        for (i, line) in names_of(e, col_w).iter().enumerate() {
            if i > 0 {
                y += KEY_NAME * TEXT_LINE;
            }
            push(&mut runs, KEY_NAME, true, false, x + indent, y, line);
        }
        let under = under_of(e, col_w);
        if under.is_empty() {
            let after = x + after_of(e);
            push(&mut runs, KEY_TEXT, false, true, after, y, &tag_of(e));
        }
        for (i, line) in under.iter().enumerate() {
            y += KEY_TEXT * if i == 0 { CATEGORY_DROP } else { TEXT_LINE };
            push(&mut runs, KEY_TEXT, false, true, x + indent, y, line);
        }
        y += KEY_NAME * NAME_LEAD;
        for l in body {
            y += KEY_TEXT * TEXT_LINE;
            push(&mut runs, KEY_TEXT, false, false, x + indent, y, &l);
        }
    }
    pages.push(KeyPage {
        on_map_page: on_map_page && pages.is_empty(),
        runs,
        icons: placed,
    });
    (pages, masks, total - printed)
}

/// Lays a map of `shape` out on `page` by `layout`, with its `key`, black on white.
///
/// The map keeps its shape. In the side and band layouts it has [`BESIDE_SHARE`] of the page's
/// width or height inside the margins and the key has the rest. The page is taken to be a right
/// one, so outer is the right; [`MapLayout::on_page`] turns the layout for a left one. A shape
/// that bleeds ([`Shape::bleeds`]) instead runs past the page by its trim (`paper_trim`), so
/// the trim lands on the page's edge: 3 mm on A5, 4.2 on A4.
///
/// In the other layouts the map is as wide as the page inside the margins, at the top margin,
/// the bottom one or centred, by the layout; if that is taller than the page inside the
/// margins, it fits the height and is centred across. A margin too large for the page leaves a
/// zero-size map at the centre.
///
/// Pixels: the map's pixel rect rounds its edges (left, top, right, bottom), then takes the size
/// as right minus left, so rounding never pushes the rect past the page. The size can differ
/// from the rounded width by one pixel.
pub fn lay_out(
    page: PageSpec,
    shape: impl Into<Shape>,
    layout: MapLayout,
    key: Option<&Key>,
) -> Sheet {
    lay_out_with(page, shape, layout, key, &Icons::new())
}

/// [`lay_out`], with the key's `icons`: a place whose icon is among them has it in place of
/// its number.
pub fn lay_out_with(
    page: PageSpec,
    shape: impl Into<Shape>,
    layout: MapLayout,
    key: Option<&Key>,
    icons: &Icons,
) -> Sheet {
    lay(page, shape.into(), layout, key, icons, true).0
}

/// [`lay_out_with`], with whether the key may run on to pages of its own, and how many places
/// it left out when it may not.
fn lay(
    page: PageSpec,
    shape: Shape,
    layout: MapLayout,
    key: Option<&Key>,
    icons: &Icons,
    run_on: bool,
) -> (Sheet, usize) {
    let (page_w, page_h) = page.page_mm();
    let margin = page.margin_mm_clamped();
    let avail_w = page_w - 2.0 * margin;
    let avail_h = page_h - 2.0 * margin;
    let ratio = if shape.ratio > 0.0 && shape.ratio.is_finite() {
        shape.ratio
    } else {
        1.0
    };
    // the largest of the map's shape inside a box
    let fit = |max_w: f64, max_h: f64| {
        let h = max_w / ratio;
        if h > max_h {
            (max_h * ratio, max_h)
        } else {
            (max_w, h)
        }
    };
    let bled = shape.bleeds(layout, page);

    let (x, y, w, h) = if bled {
        // the long side covers the page's side with the trim over at each end
        let along = if ratio >= 1.0 { page_w } else { page_h };
        let long = along / (1.0 - 2.0 * TRIM_SHARE);
        let (w, h) = if ratio >= 1.0 {
            (long, long / ratio)
        } else {
            (long * ratio, long)
        };
        let trim = long * TRIM_SHARE;
        let (x, y) = match layout {
            MapLayout::Outer => (page_w + trim - w, (page_h - h) / 2.0),
            MapLayout::Inner => (-trim, (page_h - h) / 2.0),
            MapLayout::Band => ((page_w - w) / 2.0, -trim),
            _ => ((page_w - w) / 2.0, (page_h - h) / 2.0),
        };
        (x, y, w, h)
    } else {
        let (w, h) = match layout {
            MapLayout::Outer | MapLayout::Inner => {
                fit((BESIDE_SHARE * page_w).min(avail_w), avail_h)
            }
            MapLayout::Band => fit(avail_w, (BESIDE_SHARE * page_h).min(avail_h)),
            _ => fit(avail_w, avail_h),
        };
        let x = match layout {
            MapLayout::Outer => margin + avail_w - w,
            MapLayout::Inner => margin,
            _ => margin + (avail_w - w) / 2.0,
        };
        let y = match layout.align() {
            Align::Bottom => margin + avail_h - h,
            Align::Centre => margin + (avail_h - h) / 2.0,
            Align::Top => margin,
        };
        (x, y, w, h)
    };

    let (left, top) = (mm_to_px(x), mm_to_px(y));
    let (right, bottom) = (mm_to_px(x + w), mm_to_px(y + h));

    let map = Rect {
        x: mm_to_pt(x),
        y: mm_to_pt(y),
        w: mm_to_pt(w),
        h: mm_to_pt(h),
    };
    let page_pt = (mm_to_pt(page_w), mm_to_pt(page_h));
    let margin_pt = mm_to_pt(margin);
    let inside = Area {
        left: margin_pt,
        right: page_pt.0 - margin_pt,
        top: margin_pt,
        bottom: page_pt.1 - margin_pt,
        cols: 1,
    };
    let area = |a: Area| Area {
        cols: columns_in(a.right - a.left),
        ..a
    };
    // the key's area on the map's page, and on the pages it runs on to
    let (first, full) = match layout {
        MapLayout::Top(cols) => {
            let full = Area { cols, ..inside };
            let under = Area {
                top: map.y + map.h + UNDER_MAP,
                ..full
            };
            (Some(under), full)
        }
        MapLayout::Bottom => {
            let above = Area {
                bottom: map.y - UNDER_MAP,
                ..inside
            };
            (Some(above), inside)
        }
        MapLayout::Alone => (None, inside),
        MapLayout::Outer => {
            let beside = Area {
                right: map.x - UNDER_MAP,
                ..inside
            };
            (Some(area(beside)), area(inside))
        }
        MapLayout::Inner => {
            let beside = Area {
                left: map.x + map.w + UNDER_MAP,
                ..inside
            };
            (Some(area(beside)), area(inside))
        }
        MapLayout::Band => {
            let under = Area {
                top: map.y + map.h + UNDER_MAP,
                ..inside
            };
            (Some(area(under)), area(inside))
        }
    };
    let first = first.filter(|a| a.col_w() > 0.0);
    let (key, icons, left_out) = key
        .map(|k| key_pages(k, full, first, icons, run_on))
        .unwrap_or_default();
    let sheet = Sheet {
        page: page_pt,
        map,
        map_px: ((right - left) as u32, (bottom - top) as u32),
        key,
        icons,
        inks: Inks::default(),
        bled,
        bleed: if page.bleed { mm_to_pt(BLEED_MM) } else { 0.0 },
    };
    (sheet, left_out)
}

/// A map's paper layer.
pub fn paper_of<'a>(map: &Node<'a>) -> Option<Node<'a>> {
    views::anchor(map, "paper")
}

/// A paper's choice value under `key`.
fn paper_choice(paper: Option<&Node<'_>>, key: &str) -> Option<String> {
    match paper.and_then(|p| p.value(key)) {
        Some(Value::Choice(c)) => Some(c),
        _ => None,
    }
}

/// The shape a map is drawn at, as width and height: its paper's `aspect`, stood up or laid
/// down by its `orientation` (a square has no way up), however the aspect is written. The
/// window reads this from the projection (`derived.rs`) and the print from [`sheet`]; nothing
/// else works it out.
pub(super) fn drawn(paper: Option<&Node<'_>>) -> (u32, u32) {
    let aspect = paper_choice(paper, "aspect").unwrap_or_else(|| DEFAULT_ASPECT.into());
    let parse = |a: &str| {
        a.split_once(':')
            .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))
            .filter(|(w, h)| *w > 0 && *h > 0)
    };
    let (w, h) = if aspect == "square" {
        (1, 1)
    } else {
        parse(&aspect)
            .or_else(|| parse(DEFAULT_ASPECT))
            .unwrap_or((1, 1))
    };
    let (long, short) = (w.max(h), w.min(h));
    if paper_choice(paper, "orientation").as_deref() == Some("portrait") {
        (short, long)
    } else {
        (long, short)
    }
}

/// The paper's long side in paper px. Paper space is this, whatever the window: the screen and
/// the export scale it, they never crop it.
pub const PAPER_LONG_SIDE: f64 = 1200.0;

/// A map's paper in paper px.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct PaperSize {
    pub w: f64,
    pub h: f64,
    /// [`paper_trim`], left out where there is none.
    #[serde(skip_serializing_if = "is_zero")]
    pub trim: f64,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// A map's paper in paper px, from its drawn shape alone: [`PAPER_LONG_SIDE`] on the long side.
/// The one place it is worked out: the window reads it from the projection (`derived.rs`) and
/// the hex noise tiles it.
pub fn paper_size(paper: Option<&Node<'_>>) -> PaperSize {
    let (aw, ah) = drawn(paper);
    let (aw, ah) = (f64::from(aw), f64::from(ah));
    let trim = paper_trim(paper);
    if aw >= ah {
        PaperSize {
            trim,
            w: PAPER_LONG_SIDE,
            h: (PAPER_LONG_SIDE * ah) / aw,
        }
    } else {
        PaperSize {
            trim,
            w: (PAPER_LONG_SIDE * aw) / ah,
            h: PAPER_LONG_SIDE,
        }
    }
}

/// The trim in from each edge of a trimmed shape, as a share of its long side: 3 of 216 mm.
const TRIM_SHARE: f64 = 1.0 / 72.0;

/// How far in from each edge of the paper the trim is, in paper px: 0 but on the shapes made
/// to be trimmed (`TRIMMED_ASPECTS`), where it is the 3 mm of bleed round a 216 mm long side.
pub fn paper_trim(paper: Option<&Node<'_>>) -> f64 {
    let aspect = paper_choice(paper, "aspect");
    if aspect.is_some_and(|a| TRIMMED_ASPECTS.contains(&a.as_str())) {
        PAPER_LONG_SIDE * TRIM_SHARE
    } else {
        0.0
    }
}

/// The map at `map_path` on the campaign's page, as PDF page `number` (from 1), or None when
/// there is no map there.
pub fn sheet(d: &Doc, map_path: &str, number: usize) -> Option<Sheet> {
    sheet_with(d, map_path, &Icons::new(), number)
}

/// [`sheet`], with the icons its key prints.
pub fn sheet_with(d: &Doc, map_path: &str, icons: &Icons, number: usize) -> Option<Sheet> {
    map_sheet(d, map_path, icons, number, true).map(|(sheet, _)| sheet)
}

fn map_sheet(
    d: &Doc,
    map_path: &str,
    icons: &Icons,
    number: usize,
    run_on: bool,
) -> Option<(Sheet, usize)> {
    let map = d.tree().at(map_path).filter(|n| n.type_name() == "map")?;
    let paper = paper_of(&map);
    let layout = match booklet::layout_of(d.tree(), &map) {
        Some(Value::Choice(c)) => MapLayout::parse(&c).unwrap_or_default(),
        _ => MapLayout::default(),
    };
    let key = locations::key(d, map_path);
    let (sheet, left_out) = lay(
        PageSpec::read(d),
        Shape::of(paper.as_ref()),
        layout.on_page(number),
        key.as_ref(),
        icons,
        run_on,
    );
    let inks = inks_of(d.tree(), &map);
    Some((Sheet { inks, ..sheet }, left_out))
}

/// One page of a booklet, as it prints.
#[derive(Debug, Clone)]
pub struct BookletPage {
    /// The page's name.
    pub name: String,
    /// Its place in the `pages` order, from 1 (odd is a right-hand page), and how many there are.
    pub number: usize,
    pub of: usize,
    /// Its map's path; None on a blank page.
    pub map: Option<String>,
    /// Always one page long.
    pub sheet: Sheet,
    /// How many of the key's places didn't fit on it.
    pub left_out: usize,
    /// The map is alone on its page (`map-full`), which has no room for a key.
    pub alone: bool,
}

/// The booklet's page at `page_path`, or None when there is no page there. Its side is from its
/// place in the `pages` order: the cover is page 1, a right-hand one.
pub fn page_sheet(d: &Doc, page_path: &str, icons: &Icons) -> Option<BookletPage> {
    let pages = booklet::pages(d.tree());
    let number = pages
        .iter()
        .position(|p| p.path().to_string() == page_path)?
        + 1;
    let page = &pages[number - 1];
    let name = name_of(page);
    let map = page.resolve(booklet::MAP);
    let Some(map) = map else {
        return Some(BookletPage {
            name,
            number,
            of: pages.len(),
            map: None,
            sheet: blank(d),
            left_out: 0,
            alone: false,
        });
    };
    let path = map.path().to_string();
    let (sheet, left_out) = map_sheet(d, &path, icons, number, false)?;
    let alone = matches!(
        booklet::layout_of(d.tree(), &map),
        Some(Value::Choice(c)) if MapLayout::parse(&c) == Some(MapLayout::Alone)
    );
    Some(BookletPage {
        name,
        number,
        of: pages.len(),
        map: Some(path),
        sheet,
        left_out,
        alone,
    })
}

/// Every page of the booklet, cover first; none in a collection.
pub fn booklet_pages(d: &Doc, icons: &Icons) -> Vec<BookletPage> {
    if !booklet::is_on(d.tree()) {
        return Vec::new();
    }
    booklet::pages(d.tree())
        .iter()
        .filter_map(|p| page_sheet(d, &p.path().to_string(), icons))
        .collect()
}

/// The names of the maps that are on no page, in `maps` order: a booklet doesn't print them.
pub fn unprinted(d: &Doc) -> Vec<String> {
    let pages = booklet::pages(d.tree());
    let placed: Vec<_> = pages
        .iter()
        .filter_map(|p| p.resolve(booklet::MAP))
        .map(|m| m.id())
        .collect();
    d.tree()
        .at("/maps")
        .map(|maps| maps.order("maps"))
        .unwrap_or_default()
        .iter()
        .filter(|m| !placed.contains(&m.id()))
        .map(name_of)
        .collect()
}

fn name_of(n: &Node<'_>) -> String {
    match n.value("name") {
        Some(Value::Text(t)) => t,
        _ => String::new(),
    }
}

/// A booklet's blank page: the campaign's page and bleed, in the paper colour of the first map
/// in the booklet, so it matches the printed pages (white with no map at all).
fn blank(d: &Doc) -> Sheet {
    let spec = PageSpec::read(d);
    let inks = booklet::pages(d.tree())
        .iter()
        .find_map(|p| p.resolve(booklet::MAP))
        .map(|m| inks_of(d.tree(), &m))
        .unwrap_or_default();
    let (w, h) = spec.page_mm();
    Sheet {
        page: (mm_to_pt(w), mm_to_pt(h)),
        map: Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
        map_px: (0, 0),
        key: Vec::new(),
        icons: Vec::new(),
        inks,
        bled: false,
        bleed: if spec.bleed { mm_to_pt(BLEED_MM) } else { 0.0 },
    }
}
