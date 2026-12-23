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
//!
//! The border round the map (Coordinates on the border) labels the same columns and rows
//! ([`Border`]). It is drawn over the map's outer strip, so it has no say in any name.

use rhizome_core::{Node, Value};
use serde::Serialize;

use super::print;
use super::views;

/// The tiling reaches this many hexes past the paper's edge (`hexTiles` default).
const PADDING: i32 = 2;
/// How far above its centre a hex's name sits, as a share of the hex's radius.
pub const ANCHOR: f64 = 0.62;
/// The width of the border's strip, in paper px: from the paper's edge, or its trim, to the
/// neatline.
pub const BORDER_WIDTH: f64 = 24.0;
/// The border's letters, in paper px.
pub const BORDER_TYPE: f64 = 12.0;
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
    /// The border labels every this many columns and rows, from the first.
    pub every: u32,
}

impl Grid {
    /// A map's paper and hex grid.
    pub fn of(map: &Node<'_>) -> Self {
        let grid = views::anchor(map, "hexgrid");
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
            every: match value("coordinateEvery") {
                Some(Value::Int(i)) => i.clamp(1, 10) as u32,
                _ => 1,
            },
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
    views::anchor(map, "hexgrid")
        .is_some_and(|g| matches!(g.value("coordinates"), Some(Value::Choice(c)) if c != "none"))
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
    right: i32,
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
                right: t.col,
                top: t.row,
                bottom: t.row,
            });
            n.left = n.left.min(t.col);
            n.right = n.right.max(t.col);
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
        let column = self.column(col);
        let row = self.row(row);
        Some(match self.grid.scheme {
            Scheme::Chess => format!("{}{row}", letters(column)),
            Scheme::Numeric => {
                let width = width(column.max(row));
                format!("{column:0width$}{row:0width$}")
            }
        })
    }

    /// The number of the offset column `col`, one of the named ones.
    fn column(&self, col: i32) -> u32 {
        self.grid.start_column + (col - self.left).unsigned_abs()
    }

    /// The number of the offset row `row`, one of the named ones.
    fn row(&self, row: i32) -> u32 {
        let from = if self.grid.from_bottom {
            self.bottom - row
        } else {
            row - self.top
        };
        self.grid.start_row + from.unsigned_abs()
    }

    /// What the border says round the map: every named column and row, or every nth.
    ///
    /// Columns zigzag down a pointy-top grid and rows across a flat-top one, half a hex. A
    /// label stands by the hex it sits next to: the first whose centre is inside the neatline,
    /// from that side.
    fn border(&self) -> (Vec<Label>, Vec<Label>) {
        let g = self.grid;
        let sqrt3 = 3f64.sqrt();
        let (w, h) = g.paper;
        let neat = g.inset + BORDER_WIDTH;
        // the outermost tiling columns or rows, `step` apart, whose centres are inside
        let within = |length: f64, step: f64| {
            let reach = (length / 2.0 - neat) / step;
            ((-reach + EDGE).ceil() as i32, (reach - EDGE).floor() as i32)
        };
        let shifted = |at: i32| if at & 1 == 1 { 0.5 } else { 0.0 };
        // flat: rows shift by the column beside them; pointy: columns by the row beside them
        let (near, far) = if g.flat {
            within(w, 1.5 * g.size)
        } else {
            within(h, 1.5 * g.size)
        };
        let along = |index: i32, shift: i32, length: f64| {
            length / 2.0 + sqrt3 * g.size * (f64::from(index) + shifted(shift))
        };
        let straight = |index: i32, length: f64| length / 2.0 + 1.5 * g.size * f64::from(index);
        let wanted = |number: u32, first: u32| (number - first).is_multiple_of(g.every);
        let columns = (self.left..=self.right)
            .filter(|&col| wanted(self.column(col), g.start_column))
            .map(|col| {
                let number = self.column(col);
                let (a, b) = if g.flat {
                    (straight(col, w), straight(col, w))
                } else {
                    (along(col, near, w), along(col, far, w))
                };
                Label {
                    text: match g.scheme {
                        Scheme::Chess => letters(number),
                        Scheme::Numeric => format!("{number:0w$}", w = width(number)),
                    },
                    near: a,
                    far: b,
                }
            })
            .collect();
        let rows = (self.top..=self.bottom)
            .filter(|&row| wanted(self.row(row), g.start_row))
            .map(|row| {
                let number = self.row(row);
                let (a, b) = if g.flat {
                    (along(row, near, h), along(row, far, h))
                } else {
                    (straight(row, h), straight(row, h))
                };
                Label {
                    text: match g.scheme {
                        Scheme::Chess => number.to_string(),
                        Scheme::Numeric => format!("{number:0w$}", w = width(number)),
                    },
                    near: a,
                    far: b,
                }
            })
            .collect();
        (columns, rows)
    }
}

/// The digits a numeric name's part takes.
fn width(n: u32) -> usize {
    if n > 99 {
        3
    } else {
        2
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

/// The strip round the map that names its columns and rows. It starts at the trim
/// ([`HexNames::inset`]) and ends at the neatline.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Border {
    /// How far in from each edge of the paper the neatline is, in paper px.
    pub neat: f64,
    /// The letters' size, in paper px.
    pub size: f64,
    /// Left to right: `near` is where the label stands along the top, `far` along the bottom.
    pub columns: Vec<Label>,
    /// Top to bottom: `near` is where the label stands down the left, `far` down the right.
    pub rows: Vec<Label>,
}

/// A column's or a row's label, and where it stands along the two sides that carry it.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Label {
    pub text: String,
    pub near: f64,
    pub far: f64,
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
    /// The border round the map, drawn when Coordinates asks for it.
    pub border: Border,
    #[serde(skip)]
    pub(crate) grid: Grid,
}

/// The named hexes of `grid`.
pub(crate) fn names(grid: Grid) -> HexNames {
    let mut out = HexNames {
        key: format!("{grid:?}"),
        anchor: ANCHOR,
        inset: grid.inset,
        border: Border {
            neat: grid.inset + BORDER_WIDTH,
            size: BORDER_TYPE,
            ..Border::default()
        },
        ..HexNames::default()
    };
    if let Some(naming) = Naming::of(&grid) {
        (out.border.columns, out.border.rows) = naming.border();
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
