//! The printed page, laid out once (epic 33 story 3): where a map sits on the campaign's page
//! and where each line of its key goes. The PDF draws from a [`Sheet`] today and Booklet mode
//! will (epic 32 story 5), so the window and the print never lay a page out twice.
//!
//! Everything a [`Sheet`] holds is in points from the page's top-left, except the map's pixel
//! size. [`lay_out`] is pure; [`sheet`] reads the page, the map's shape, its layout and its key
//! from the document and calls it. Neither reads a file: a place's icon (epic 39) comes in
//! as its mask ([`Icons`]), through [`lay_out_with`] or [`sheet_with`].

use std::collections::BTreeMap;

use rhizome_core::{Node, Value};
use rhizome_pom::Document;

use super::icon::Mask;
use super::kinds::{
    DEFAULT_ASPECT, DEFAULT_PAGE_MARGIN_MM, DEFAULT_PAGE_ORIENTATION, DEFAULT_PAGE_SIZE,
    TRIMMED_ASPECTS,
};
use super::locations::{self, Key, KeyEntry};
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
        }
    }

    fn align(self) -> Align {
        match self {
            Self::Top(_) => Align::Top,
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
}

impl Default for PageSpec {
    fn default() -> Self {
        Self {
            size: PageSize::parse(DEFAULT_PAGE_SIZE).unwrap_or(PageSize::A5),
            landscape: DEFAULT_PAGE_ORIENTATION == "landscape",
            margin_mm: DEFAULT_PAGE_MARGIN_MM,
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
        page
    }
}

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

/// Where the key may go on a page: between two heights, in points from the page's top.
#[derive(Debug, Clone, Copy)]
struct Band {
    top: f64,
    bottom: f64,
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

/// The key's pages and the masks they draw. With `first`, it starts on the map's own page in that band, when the heading
/// and the first place fit there; it runs on to pages of its own, filling `cols` columns top to
/// bottom, left to right, before a new page. Empty when no place prints.
fn key_pages(
    key: &Key,
    page: (f64, f64),
    margin: f64,
    first: Option<Band>,
    cols: usize,
    icons: &Icons,
) -> (Vec<KeyPage>, Vec<Mask>) {
    let entries: Vec<&KeyEntry> = key.printable().collect();
    if entries.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let cols = cols.max(1);
    let width = page.0 - 2.0 * margin;
    let col_w = (width - COLUMN_GAP * (cols - 1) as f64) / cols as f64;
    let full = Band {
        top: margin,
        bottom: page.1 - margin,
    };
    let indent = text_width("000 ", KEY_NAME);
    let body_of = |e: &KeyEntry| -> Vec<String> {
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
    let after_of = |e: &KeyEntry| {
        indent + text_width(&name_of(e), KEY_NAME) * BOLD_WIDTH + KEY_NAME * NAME_TO_CATEGORY
    };
    // the grey lines under the name; none when the tag fits after it
    let under_of = |e: &KeyEntry| -> Vec<String> {
        let tag = tag_of(e);
        if after_of(e) + text_width(&tag, KEY_TEXT) <= col_w {
            Vec::new()
        } else {
            wrap(&tag, KEY_TEXT, col_w - indent)
        }
    };
    let height_of = |e: &KeyEntry, body: &[String]| {
        let under = match under_of(e).len() {
            0 => 0.0,
            n => KEY_TEXT * (CATEGORY_DROP + (n - 1) as f64 * TEXT_LINE),
        };
        KEY_GAP + KEY_NAME * (1.0 + NAME_LEAD) + under + body.len() as f64 * KEY_TEXT * TEXT_LINE
    };
    let heading = KEY_TITLE * (1.0 + TITLE_GAP);
    let first =
        first.filter(|b| b.top + heading + height_of(entries[0], &body_of(entries[0])) <= b.bottom);
    let on_map_page = first.is_some();

    let mut pages: Vec<KeyPage> = Vec::new();
    let mut runs: Vec<Run> = Vec::new();
    let mut masks: Vec<Mask> = Vec::new();
    let mut placed: Vec<IconAt> = Vec::new();
    let mut band = first.unwrap_or(full);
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
    let mut y = band.top;
    let mut col = 0;
    let mut in_col = 0;
    let title = if key.map.trim().is_empty() {
        "Key".to_string()
    } else {
        format!("Key to {}", key.map.trim())
    };
    y += KEY_TITLE;
    push(&mut runs, KEY_TITLE, true, false, margin, y, &title);
    y += KEY_TITLE * TITLE_GAP;
    // the columns start under the heading on its page
    let mut col_top = y;
    for e in entries {
        let body = body_of(e);
        if y + height_of(e, &body) > band.bottom && in_col > 0 {
            col += 1;
            in_col = 0;
            if col == cols {
                pages.push(KeyPage {
                    on_map_page: on_map_page && pages.is_empty(),
                    runs: std::mem::take(&mut runs),
                    icons: std::mem::take(&mut placed),
                });
                band = full;
                col = 0;
                col_top = band.top;
            }
            y = col_top;
        }
        in_col += 1;
        let x = margin + col as f64 * (col_w + COLUMN_GAP);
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
        push(&mut runs, KEY_NAME, true, false, x + indent, y, &name_of(e));
        let under = under_of(e);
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
    (pages, masks)
}

/// Lays a map of width over height `aspect` out on `page` by `layout`, with its `key`.
///
/// The map keeps its shape and is as wide as the page inside the margins, at the top margin,
/// the bottom one or centred, by the layout; if that is taller than the page inside the
/// margins, it fits the height and is centred across. A margin too large for the page leaves a
/// zero-size map at the centre.
///
/// Pixels: the map's pixel rect rounds its edges (left, top, right, bottom), then takes the size
/// as right minus left, so rounding never pushes the rect past the page. The size can differ
/// from the rounded width by one pixel.
pub fn lay_out(page: PageSpec, aspect: f64, layout: MapLayout, key: Option<&Key>) -> Sheet {
    lay_out_with(page, aspect, layout, key, &Icons::new())
}

/// [`lay_out`], with the key's `icons`: a place whose icon is among them has it in place of
/// its number.
pub fn lay_out_with(
    page: PageSpec,
    aspect: f64,
    layout: MapLayout,
    key: Option<&Key>,
    icons: &Icons,
) -> Sheet {
    let (page_w, page_h) = page.page_mm();
    let margin = page.margin_mm_clamped();
    let avail_w = page_w - 2.0 * margin;
    let avail_h = page_h - 2.0 * margin;
    let ratio = if aspect > 0.0 && aspect.is_finite() {
        aspect
    } else {
        1.0
    };

    let mut w = avail_w;
    let mut h = w / ratio;
    if h > avail_h {
        h = avail_h;
        w = h * ratio;
    }
    let y = match layout.align() {
        Align::Bottom => margin + avail_h - h,
        Align::Centre => margin + (avail_h - h) / 2.0,
        Align::Top => margin,
    };
    let x = margin + (avail_w - w) / 2.0;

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
    let (band, cols) = match layout {
        MapLayout::Top(cols) => (
            Some(Band {
                top: map.y + map.h + UNDER_MAP,
                bottom: page_pt.1 - margin_pt,
            }),
            cols,
        ),
        MapLayout::Bottom => (
            Some(Band {
                top: margin_pt,
                bottom: map.y - UNDER_MAP,
            }),
            1,
        ),
        MapLayout::Alone => (None, 1),
    };
    let (key, icons) = key
        .map(|k| key_pages(k, page_pt, margin_pt, band, cols, icons))
        .unwrap_or_default();
    Sheet {
        page: page_pt,
        map,
        map_px: ((right - left) as u32, (bottom - top) as u32),
        key,
        icons,
    }
}

/// A map's paper layer.
pub fn paper_of<'a>(map: &Node<'a>) -> Option<Node<'a>> {
    map.order("layers")
        .into_iter()
        .find(|n| n.type_name() == "paper")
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
}

/// A map's paper in paper px, from its drawn shape alone: [`PAPER_LONG_SIDE`] on the long side.
/// The one place it is worked out: the window reads it from the projection (`derived.rs`) and
/// the hex noise tiles it.
pub fn paper_size(paper: Option<&Node<'_>>) -> PaperSize {
    let (aw, ah) = drawn(paper);
    let (aw, ah) = (f64::from(aw), f64::from(ah));
    if aw >= ah {
        PaperSize {
            w: PAPER_LONG_SIDE,
            h: (PAPER_LONG_SIDE * ah) / aw,
        }
    } else {
        PaperSize {
            w: (PAPER_LONG_SIDE * aw) / ah,
            h: PAPER_LONG_SIDE,
        }
    }
}

/// How far in from each edge of the paper the trim is, in paper px: 0 but on the shapes made
/// to be trimmed (`TRIMMED_ASPECTS`), where it is the 3 mm of bleed round a 216 mm long side.
pub fn paper_trim(paper: Option<&Node<'_>>) -> f64 {
    let aspect = paper_choice(paper, "aspect");
    if aspect.is_some_and(|a| TRIMMED_ASPECTS.contains(&a.as_str())) {
        PAPER_LONG_SIDE / 72.0
    } else {
        0.0
    }
}

/// The drawn shape's width over height.
fn paper_aspect(paper: Option<&Node<'_>>) -> f64 {
    let (w, h) = drawn(paper);
    f64::from(w) / f64::from(h)
}

/// The map at `map_path` on the campaign's page, or None when there is no map there.
pub fn sheet(d: &Doc, map_path: &str) -> Option<Sheet> {
    sheet_with(d, map_path, &Icons::new())
}

/// [`sheet`], with the icons its key prints.
pub fn sheet_with(d: &Doc, map_path: &str, icons: &Icons) -> Option<Sheet> {
    let map = d.tree().at(map_path).filter(|n| n.type_name() == "map")?;
    let paper = paper_of(&map);
    let layout = match map.value("layout") {
        Some(Value::Choice(c)) => MapLayout::parse(&c).unwrap_or_default(),
        _ => MapLayout::default(),
    };
    let key = locations::key(d, map_path);
    Some(lay_out_with(
        PageSpec::read(d),
        paper_aspect(paper.as_ref()),
        layout,
        key.as_ref(),
        icons,
    ))
}
