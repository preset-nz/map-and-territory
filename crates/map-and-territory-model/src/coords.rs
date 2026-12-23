//! What a hex is called (epic 38, disco-07): the name people say, "C4" or "0304", worked out
//! here so the status bar, the grid, the key and scripts all say the same thing.
//!
//! A hex has a name when its centre and the name's anchor, above the centre, are both on the
//! paper, and inside the trim on a shape made to be trimmed (`print::paper_trim`). Columns
//! count from the leftmost named column; rows from the topmost named row in any column, or from the bottom-most when rows count up. Columns and rows are the tiling's
//! offset ones ([`tiles`]): odd rows sit half a hex right on a pointy-top grid, odd columns
//! half a hex down on a flat-top one.
//!
//! - `chess`: the column as letters (A to Z, then AA), the row as a number: `C4`.
//! - `numeric`: column then row in two digits each, `0304`. When either is past 99, both take
//!   three, so a name is four digits or six and reads one way.

use rhizome_core::{Node, Value};
use serde::Serialize;

use super::print;

/// The tiling reaches this many hexes past the paper's edge (`hexTiles` default).
const PADDING: i32 = 2;
/// How far above its centre a hex's name sits, as a share of the hex's radius.
pub const ANCHOR: f64 = 0.62;
/// Slack for a centre or anchor exactly on the paper's edge.
const EDGE: f64 = 1e-6;

/// How names are written.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    #[default]
    Chess,
    Numeric,
}

/// Everything a hex's name depends on: the paper, the grid on it and how it is counted.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Grid {
    /// The paper in paper px (`print::paper_size`).
    pub paper: (f64, f64),
    /// How far in from each edge the trim is, in paper px (`print::paper_trim`).
    pub inset: f64,
    /// A hex's radius, centre to corner, in paper px.
    pub size: f64,
    /// Flat-top hexes; else pointy-top.
    pub flat: bool,
    pub scheme: Scheme,
    /// The leftmost named column's number.
    pub start_column: u32,
    /// The first named row's number: the top one, or the bottom one with `from_bottom`.
    pub start_row: u32,
    /// Rows count up the page.
    pub from_bottom: bool,
}

impl Grid {
    /// A map's paper and hex grid.
    pub fn of(map: &Node<'_>) -> Self {
        let grid = map
            .order("layers")
            .into_iter()
            .find(|n| n.type_name() == "hexgrid");
        let value = |key: &str| grid.as_ref().and_then(|g| g.value(key));
        let is =
            |key: &str, choice: &str| matches!(value(key), Some(Value::Choice(c)) if c == choice);
        let start = |key: &str| match value(key) {
            Some(Value::Int(i)) => i.clamp(1, 999) as u32,
            _ => 1,
        };
        let sheet = print::paper_of(map);
        let paper = print::paper_size(sheet.as_ref());
        Self {
            paper: (paper.w, paper.h),
            inset: print::paper_trim(sheet.as_ref()),
            size: match value("size") {
                Some(Value::Float(f)) => f,
                Some(Value::Int(i)) => i as f64,
                _ => 16.0,
            }
            .max(4.0),
            flat: is("orientation", "flat"),
            scheme: if is("coordinateScheme", "numeric") {
                Scheme::Numeric
            } else {
                Scheme::Chess
            },
            start_column: start("startColumn"),
            start_row: start("startRow"),
            from_bottom: is("rowsFrom", "bottom"),
        }
    }

    /// Whether the hex at this offset column and row has a name.
    fn on_paper(&self, col: i32, row: i32) -> bool {
        let sqrt3 = 3f64.sqrt();
        let (w, h) = self.paper;
        let (x, y) = if self.flat {
            let shift = if col & 1 == 1 { 0.5 } else { 0.0 };
            (
                1.5 * self.size * f64::from(col),
                sqrt3 * self.size * (f64::from(row) + shift),
            )
        } else {
            let shift = if row & 1 == 1 { 0.5 } else { 0.0 };
            (
                sqrt3 * self.size * (f64::from(col) + shift),
                1.5 * self.size * f64::from(row),
            )
        };
        let (x, y) = (x + w / 2.0, y + h / 2.0);
        let anchor = y - ANCHOR * self.size;
        let low = self.inset - EDGE;
        x >= low && x <= w - low && anchor >= low && y <= h - low
    }
}

/// One hex of the tiling: its offset column and row, and its axial coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tile {
    pub col: i32,
    pub row: i32,
    pub q: i32,
    pub r: i32,
}

/// The hexes tiled over a paper and a little past it, centred on the paper's middle, in the
/// order `hexTiles` in the renderer visits them: column by column on a flat-top grid, row by
/// row on a pointy-top one.
pub(crate) fn tiles(paper: (f64, f64), radius: f64, flat: bool) -> impl Iterator<Item = Tile> {
    let sqrt3 = 3f64.sqrt();
    let (col_step, row_step) = if flat {
        (1.5 * radius, sqrt3 * radius)
    } else {
        (sqrt3 * radius, 1.5 * radius)
    };
    let reach = |length: f64, step: f64| {
        let count = (length / step).ceil() as i32 + PADDING;
        (f64::from(count) / 2.0).ceil() as i32
    };
    let (cmax, rmax) = (reach(paper.0, col_step), reach(paper.1, row_step));
    let (outer, inner) = if flat { (cmax, rmax) } else { (rmax, cmax) };
    (-outer..=outer).flat_map(move |a| {
        (-inner..=inner).map(move |b| {
            let (col, row) = if flat { (a, b) } else { (b, a) };
            let (q, r) = if flat {
                (col, row - ((col - (col & 1)) >> 1))
            } else {
                (col - ((row - (row & 1)) >> 1), row)
            };
            Tile { col, row, q, r }
        })
    })
}

/// The offset column and row of the hex at axial `(q, r)`: [`tiles`] the other way round.
fn offset(q: i32, r: i32, flat: bool) -> (i32, i32) {
    if flat {
        (q, r + ((q - (q & 1)) >> 1))
    } else {
        (q + ((r - (r & 1)) >> 1), r)
    }
}

/// Whether the map prints its hexes' names (the grid's Coordinates).
pub(crate) fn printed(map: &Node<'_>) -> bool {
    map.order("layers")
        .into_iter()
        .find(|n| n.type_name() == "hexgrid")
        .is_some_and(|g| matches!(g.value("coordinates"), Some(Value::Choice(c)) if c == "cells"))
}

/// Where the hex at axial `(q, r)` stands in reading order: its row from the top of the page,
/// then its column from the left, however the rows are numbered.
pub(crate) fn reading(q: i64, r: i64, flat: bool) -> (i32, i32) {
    let (col, row) = offset(within(q), within(r), flat);
    (row, col)
}

/// A stored coordinate as the tiling's: anything this far out is off every paper.
fn within(n: i64) -> i32 {
    n.clamp(-1_000_000, 1_000_000) as i32
}

/// A grid with the column and rows it counts from found, so naming many hexes looks for them
/// once.
pub(crate) struct Naming<'a> {
    grid: &'a Grid,
    left: i32,
    top: i32,
    bottom: i32,
}

impl<'a> Naming<'a> {
    /// None when no hex of the grid has a name.
    pub(crate) fn of(grid: &'a Grid) -> Option<Self> {
        let mut found: Option<Self> = None;
        for t in tiles(grid.paper, grid.size, grid.flat) {
            if !grid.on_paper(t.col, t.row) {
                continue;
            }
            let n = found.get_or_insert(Self {
                grid,
                left: t.col,
                top: t.row,
                bottom: t.row,
            });
            n.left = n.left.min(t.col);
            n.top = n.top.min(t.row);
            n.bottom = n.bottom.max(t.row);
        }
        found
    }

    /// The name of the hex at axial `(q, r)`, None off the paper: [`name`], counted once.
    pub(crate) fn hex(&self, q: i64, r: i64) -> Option<String> {
        let (col, row) = offset(within(q), within(r), self.grid.flat);
        self.at(col, row)
    }

    /// The name of the hex at this offset column and row, None off the paper.
    fn at(&self, col: i32, row: i32) -> Option<String> {
        if !self.grid.on_paper(col, row) {
            return None;
        }
        let column = self.grid.start_column + (col - self.left).unsigned_abs();
        let from = if self.grid.from_bottom {
            self.bottom - row
        } else {
            row - self.top
        };
        let row = self.grid.start_row + from.unsigned_abs();
        Some(match self.grid.scheme {
            Scheme::Chess => format!("{}{row}", letters(column)),
            Scheme::Numeric => {
                let width = if column > 99 || row > 99 { 3 } else { 2 };
                format!("{column:0width$}{row:0width$}")
            }
        })
    }
}

/// 1 is A, 26 is Z, 27 is AA.
fn letters(mut n: u32) -> String {
    let mut out = Vec::new();
    while n > 0 {
        n -= 1;
        out.push(b'A' + (n % 26) as u8);
        n /= 26;
    }
    out.iter().rev().map(|&b| char::from(b)).collect()
}

/// The name of the hex at axial `(q, r)`, or None where it has none.
pub fn name(q: i32, r: i32, grid: &Grid) -> Option<String> {
    let (col, row) = offset(q, r, grid.flat);
    // off the paper needs no counting
    if !grid.on_paper(col, row) {
        return None;
    }
    Naming::of(grid)?.at(col, row)
}

/// The axial `(q, r)` of the hex called `text`, or None when no hex of this map is. Takes a
/// name as [`name`] writes it, in either case: no spaces and no other zero padding.
pub fn parse(text: &str, grid: &Grid) -> Option<(i32, i32)> {
    let want = text.to_ascii_uppercase();
    let naming = Naming::of(grid)?;
    tiles(grid.paper, grid.size, grid.flat)
        .find(|t| naming.at(t.col, t.row).as_deref() == Some(want.as_str()))
        .map(|t| (t.q, t.r))
}

/// Every named hex of one map, parallel arrays so the mirror stays small: hex `i` is axial
/// `(q[i], r[i])`, called `name[i]`.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct HexNames {
    /// Changes whenever the names can: what the webview keys a drawing on.
    pub key: String,
    pub q: Vec<i32>,
    pub r: Vec<i32>,
    pub name: Vec<String>,
    /// [`ANCHOR`], carried so the drawing sets a name where the rule that names a hex looked.
    pub anchor: f64,
    /// The trim in from each edge ([`Grid::inset`]): the drawing leaves out a name it would cut.
    pub inset: f64,
    #[serde(skip)]
    pub(crate) grid: Grid,
}

/// The named hexes of `grid`.
pub(crate) fn names(grid: Grid) -> HexNames {
    let mut out = HexNames {
        key: format!("{grid:?}"),
        anchor: ANCHOR,
        inset: grid.inset,
        ..HexNames::default()
    };
    if let Some(naming) = Naming::of(&grid) {
        for t in tiles(grid.paper, grid.size, grid.flat) {
            if let Some(name) = naming.at(t.col, t.row) {
                out.q.push(t.q);
                out.r.push(t.r);
                out.name.push(name);
            }
        }
    }
    out.grid = grid;
    out
}
