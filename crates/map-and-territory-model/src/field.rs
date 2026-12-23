//! A smooth signed distance field round a set of hexes, and the lines read from it (epic 36).
//! It takes hex sets and knows nothing about what they mean.
//!
//! The set's hex steps are taken out before any distance is measured: each boundary is a loop
//! round its hexes, and each loop is low-passed along its length. How much of the steps is
//! taken out is the line's looseness (`outline_of`). A blur
//! of the raster can't do this. The zigzag of a hex boundary repeats every three radii, so a
//! blur wide enough to flatten it also removes a one-hex island or channel. A loop's two
//! longest modes are always kept, so a loop can round off but never vanish, and two sides of a
//! channel are smoothed apart from each other.
//!
//! Distances are then measured to those smooth loops on a raster in paper px, a seeded wobble
//! is added, and marching squares gives the paths. Negative is inside.
//!
//! Which side of a line a hex's centre is on is never changed: it is how a map is read. Where
//! smoothing or wobble would take a line past one, the field is pushed back round that centre.

use std::collections::BTreeSet;
use std::f64::consts::TAU;

use serde::Serialize;

use super::noise::Perlin;

/// Axial hexes `(q, r)`.
pub type Hexes = BTreeSet<(i64, i64)>;

/// Raster spacing in paper px. Lines are interpolated between samples, so they are much
/// finer than this.
pub const STEP: f64 = 3.0;
/// How far the raster reaches past the paper, in hex widths, so a line is never pinched at
/// the frame.
const MARGIN: f64 = 2.0;
/// Loops are traced this many radii past the raster, so where they close is never seen.
const BEYOND: f64 = 6.0;
/// A wall's lumps and the knots on them, as (wavelength, amplitude) in hex radii.
const LUMP: (f64, f64) = (1.7, 0.22);
const KNOT: (f64, f64) = (0.7, 0.07);
/// The looseness of a line nobody has set: the middle of the slider.
pub const LOOSENESS: f64 = 0.5;
/// The low pass's `cut` at looseness 0, the default and 1: the wavelength at which a loop's
/// detail is halved, in hex radii. The worst hex zigzag is about 3.5 radii long along the loop,
/// so at the default it keeps a twentieth, and a bay four hexes across is kept whole.
const CUTS: [f64; 3] = [TIGHT_CUT, DEFAULT_CUT, LOOSE_CUT];
const TIGHT_CUT: f64 = 1.5;
const DEFAULT_CUT: f64 = 4.75;
const LOOSE_CUT: f64 = 9.5;

/// What a looseness, 0 to 1, does to a loop before it is measured from: how far its hex corners
/// are pulled in (0, the painted outline itself; 1, the loop through the midpoints of its hex
/// edges), and the low pass's cut in hex radii.
///
/// - 0 to the default: the corners come in and the cut grows from one that only softens a
///   corner to one that takes the hex steps out.
/// - The default to 1: the loop stays through the midpoints and the cut doubles, which lets go
///   of single hexes and then of small bays. Hex centres still hold the line (`keep_centres`).
///
/// Both run evenly with the slider, so there are no jumps between.
fn outline_of(looseness: f64) -> (f64, f64) {
    let l = looseness.clamp(0.0, 1.0);
    let [tight, middle, loose] = CUTS;
    if l <= LOOSENESS {
        let u = l / LOOSENESS;
        (u, tight + (middle - tight) * u)
    } else {
        let u = (l - LOOSENESS) / (1.0 - LOOSENESS);
        (1.0, middle + (loose - middle) * u)
    }
}

/// How sharply the low pass turns at `CUT`. Sharper rings beside headlands; softer either
/// keeps the zigzag or rounds off the bays.
const ORDER: i32 = 8;
/// Spacing of a loop's points while it is smoothed, in hex radii.
const SPACING: f64 = 0.2;
/// The distance where there is no line to measure to.
const FAR: f32 = 1.0e6;
/// How far inside or outside a hex's centre is held, in hex radii: room for the stroke and a
/// little water or land round it.
const CLEAR: f64 = 0.25;
/// How far a path may move when points are dropped from it, in paper px.
const TOLERANCE: f64 = 0.25;

/// The six neighbours in turning order, so `i` and `i + 1` share a corner.
pub(crate) const NEIGHBOURS: [(i64, i64); 6] = [(1, 0), (1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1)];

/// The hex grid on its paper. Paper px, the origin at the paper's top left and the grid's at
/// its centre, as the window lays hexes out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// A hex's radius.
    pub size: f64,
    /// Flat-topped hexes; else pointed.
    pub flat: bool,
    pub paper: (f64, f64),
}

impl Grid {
    pub fn centre(&self, (q, r): (i64, i64)) -> (f64, f64) {
        let (q, r, s) = (q as f64, r as f64, self.size);
        let sqrt3 = 3f64.sqrt();
        let (x, y) = if self.flat {
            (s * 1.5 * q, s * sqrt3 * (r + q / 2.0))
        } else {
            (s * sqrt3 * (q + r / 2.0), s * 1.5 * r)
        };
        (self.paper.0 / 2.0 + x, self.paper.1 / 2.0 + y)
    }

    /// The hex a point of the paper is in.
    pub fn hex_at(&self, x: f64, y: f64) -> (i64, i64) {
        let (x, y) = (x - self.paper.0 / 2.0, y - self.paper.1 / 2.0);
        let third = 3f64.sqrt() / 3.0;
        let (q, r) = if self.flat {
            (2.0 / 3.0 * x, -x / 3.0 + third * y)
        } else {
            (third * x - y / 3.0, 2.0 / 3.0 * y)
        };
        let (q, r) = (q / self.size, r / self.size);
        // cube rounding: the coordinate that moved most is remade from the other two
        let s = -q - r;
        let (mut a, mut b, c) = (q.round(), r.round(), s.round());
        let (da, db, dc) = ((a - q).abs(), (b - r).abs(), (c - s).abs());
        if da > db && da > dc {
            a = -b - c;
        } else if db > dc {
            b = -a - c;
        }
        (a as i64, b as i64)
    }

    /// Whether a hex's centre is on the paper.
    fn on_paper(&self, h: (i64, i64)) -> bool {
        let (x, y) = self.centre(h);
        (0.0..=self.paper.0).contains(&x) && (0.0..=self.paper.1).contains(&y)
    }

    /// The hex on the paper nearest one that is off it.
    fn nearest_on_paper(&self, h: (i64, i64)) -> (i64, i64) {
        let (x, y) = self.centre(h);
        let inset = |v: f64, max: f64| {
            let i = self.size.min(max / 2.0);
            v.clamp(i, max - i)
        };
        let near = self.hex_at(inset(x, self.paper.0), inset(y, self.paper.1));
        std::iter::once((0, 0))
            .chain(NEIGHBOURS)
            .map(|d| (near.0 + d.0, near.1 + d.1))
            .filter(|&n| self.on_paper(n))
            .min_by(|&a, &b| {
                let far = |n| {
                    let (nx, ny) = self.centre(n);
                    (nx - x).hypot(ny - y)
                };
                far(a).total_cmp(&far(b))
            })
            .unwrap_or(near)
    }
}

/// How much the lines wander: the map's hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hand {
    #[default]
    Clean,
    Drawn,
    Scratched,
}

impl Hand {
    /// Wobble octaves as (wavelength, amplitude) in paper px. The fine one matches the knots
    /// of the drawn and scratched hands on furniture; a coast is long, so it also wanders.
    fn octaves(self) -> &'static [(f64, f64)] {
        match self {
            Self::Clean => &[],
            Self::Drawn => &[(46.0, 2.6), (17.0, 1.1)],
            Self::Scratched => &[(38.0, 3.4), (11.0, 2.0), (5.0, 0.8)],
        }
    }
}

/// A line in paper px: `x0, y0, x1, y1, …`. A closed one doesn't repeat its first point.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Path {
    pub closed: bool,
    pub points: Vec<f32>,
}

/// A signed distance to a set's smoothed edge at every sample of a raster: negative inside.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// Where sample (0, 0) is, in paper px.
    origin: (f64, f64),
    cols: usize,
    rows: usize,
    /// Paper px between samples: `STEP`, or twice it once `halved`.
    step: f64,
    values: Vec<f32>,
}

impl Field {
    /// The field round `set`. A hex off the paper and not in the set takes the class of its
    /// nearest hex on the paper, so a set painted to the edge runs off the sheet. The same
    /// input gives the same field; `seed` only moves the wobble, and `looseness` is how far
    /// the line runs from the hex steps (`outline_of`).
    pub fn of(grid: Grid, set: &Hexes, hand: Hand, seed: &str, looseness: f64) -> Self {
        let (mut field, hexes) = Self::smooth(grid, set, looseness);
        field.add(&wobble(&field, hand, seed));
        field.keep_centres(grid, &hexes, looseness);
        field
    }

    /// As [`Field::of`], lumped like a wall of laid stone: the drawn and scratched hands also
    /// push the line in and out by parts of a hex. A clean one stays as smooth as `of`.
    pub fn walled(grid: Grid, set: &Hexes, hand: Hand, seed: &str, looseness: f64) -> Self {
        let (mut field, hexes) = Self::smooth(grid, set, looseness);
        field.add(&wobble(&field, hand, seed));
        let s = grid.size;
        let lumps = match hand {
            Hand::Clean => vec![],
            Hand::Drawn | Hand::Scratched => {
                vec![(LUMP.0 * s, LUMP.1 * s), (KNOT.0 * s, KNOT.1 * s)]
            }
        };
        field.add(&noise_of(&field, &lumps, &format!("{seed}:stone")));
        field.keep_centres(grid, &hexes, looseness);
        field
    }

    /// The fields round `core` and round `core` and `fringe` together, sharing one wobble.
    /// The first is never less than the second, so their lines don't cross.
    pub fn nested(
        grid: Grid,
        core: &Hexes,
        fringe: &Hexes,
        hand: Hand,
        seed: &str,
        looseness: f64,
    ) -> (Self, Self) {
        let union =
            (!fringe.is_subset(core)).then(|| -> Hexes { core.union(fringe).copied().collect() });
        // the two sets are measured side by side: it is most of the work
        let (core_field, union_field) = std::thread::scope(|s| {
            let beside = union
                .as_ref()
                .map(|u| s.spawn(move || Self::smooth(grid, u, looseness)));
            let first = Self::smooth(grid, core, looseness);
            (first, beside.map(joined))
        });
        let (mut inner, hexes) = core_field;
        let noise = wobble(&inner, hand, seed);
        inner.add(&noise);
        inner.keep_centres(grid, &hexes, looseness);
        let Some((mut outer, hexes)) = union_field else {
            return (inner.clone(), inner);
        };
        outer.add(&noise);
        outer.keep_centres(grid, &hexes, looseness);
        inner.join(&outer, grid, fringe.difference(core));
        // loops are smoothed one set at a time, so where the two run together they can
        // differ by a hair either way
        for (i, o) in inner.values.iter_mut().zip(&outer.values) {
            *i = i.max(*o);
        }
        (inner, outer)
    }

    /// The distance to the set's smoothed loops, and the hexes they were traced from.
    fn smooth(grid: Grid, set: &Hexes, looseness: f64) -> (Self, Classes) {
        let margin = MARGIN * 3f64.sqrt() * grid.size;
        let mut field = Self {
            origin: (-margin, -margin),
            cols: ((grid.paper.0 + 2.0 * margin) / STEP).ceil() as usize + 1,
            rows: ((grid.paper.1 + 2.0 * margin) / STEP).ceil() as usize + 1,
            step: STEP,
            values: Vec::new(),
        };
        let hexes = Classes::of(grid, set, margin + BEYOND * grid.size);
        let mut segments = Vec::new();
        let (pulled, cut) = outline_of(looseness);
        for ring in hexes.loops(grid, pulled) {
            let ring = low_pass(&resample(&ring, SPACING * grid.size), cut * grid.size);
            for i in 0..ring.len() {
                segments.push((ring[i], ring[(i + 1) % ring.len()]));
            }
        }
        field.values = field.distances(&segments);
        (field, hexes)
    }

    /// Holds every hex centre on its own side, `CLEAR` from the line, and a little more above
    /// the default looseness, where the pushes are the steepest. A centre that isn't gets
    /// a round, level-topped push that fades to nothing before the next centre: about three
    /// radii across and far gentler than the field itself, so a line bends past the centre
    /// without a bump.
    fn keep_centres(&mut self, grid: Grid, hexes: &Classes, looseness: f64) {
        // neighbouring centres are √3 radii apart; stopping short of that, one push never
        // moves another centre
        let reach = (3f64.sqrt() * grid.size - 1.5 * STEP).max(grid.size);
        let bump = |d: f64| (1.0 - (d / reach).powi(2)).max(0.0).powi(2);
        let over = ((looseness - LOOSENESS) / (1.0 - LOOSENESS)).clamp(0.0, 1.0);
        let clear = (CLEAR + 0.05 * over) * grid.size;
        let (far_x, far_y) = self.position(self.cols - 1, self.rows - 1);
        for (hex, inside) in hexes.iter() {
            let (x, y) = grid.centre(hex);
            if !(self.origin.0..=far_x).contains(&x) || !(self.origin.1..=far_y).contains(&y) {
                continue;
            }
            let side = if inside { -1.0 } else { 1.0 };
            let short = clear - side * self.at(x, y);
            if short <= 0.0 {
                continue;
            }
            let cell = |v: f64, o: f64, n: usize| {
                let lo = ((v - reach - o) / STEP).floor().max(0.0) as usize;
                let hi = (((v + reach - o) / STEP).ceil() as usize).min(n - 1);
                lo..=hi
            };
            // the centre lies between samples, which see a little less than the whole push
            let got = {
                let fx = (x - self.origin.0) / STEP;
                let fy = (y - self.origin.1) / STEP;
                let (u, v) = (fx.fract(), fy.fract());
                let at = |c: f64, r: f64| {
                    let (px, py) = (self.origin.0 + c * STEP, self.origin.1 + r * STEP);
                    bump((px - x).hypot(py - y))
                };
                let (c, r) = (fx.floor(), fy.floor());
                (at(c, r) * (1.0 - u) + at(c + 1.0, r) * u) * (1.0 - v)
                    + (at(c, r + 1.0) * (1.0 - u) + at(c + 1.0, r + 1.0) * u) * v
            };
            let push = side * short / got;
            for r in cell(y, self.origin.1, self.rows) {
                for c in cell(x, self.origin.0, self.cols) {
                    let (px, py) = self.position(c, r);
                    self.values[r * self.cols + c] += (push * bump((px - x).hypot(py - y))) as f32;
                }
            }
        }
    }

    /// Makes this field the same as `outer` away from the `fringe`, where both sets have the
    /// same edge. Each loop is smoothed as a whole, so the flats at one end of a shore shift
    /// the other end's line, and more the looser it is: the land would stop short of the coast
    /// line.
    fn join<'a>(&mut self, outer: &Self, grid: Grid, fringe: impl Iterator<Item = &'a (i64, i64)>) {
        // kept apart within `near` of a fringe hex's centre, joined beyond `away`; `away` is
        // well inside the rings a spill hex looks through for its terrain
        let (near, away) = (2.5 * grid.size, 4.5 * grid.size);
        let mut apart = vec![0.0f64; self.values.len()];
        for &h in fringe {
            let (x, y) = grid.centre(h);
            let span = |v: f64, o: f64, n: usize| {
                let lo = ((v - away - o) / STEP).floor().max(0.0) as usize;
                let hi = ((v + away - o) / STEP).ceil().max(0.0) as usize;
                lo..n.min(hi + 1)
            };
            for r in span(y, self.origin.1, self.rows) {
                for c in span(x, self.origin.0, self.cols) {
                    let (px, py) = self.position(c, r);
                    let t = ((away - (px - x).hypot(py - y)) / (away - near)).clamp(0.0, 1.0);
                    let at = &mut apart[r * self.cols + c];
                    *at = at.max(t * t * (3.0 - 2.0 * t));
                }
            }
        }
        for ((i, o), apart) in self.values.iter_mut().zip(&outer.values).zip(apart) {
            *i += (f64::from(*o - *i) * (1.0 - apart)) as f32;
        }
    }

    fn add(&mut self, other: &[f32]) {
        for (v, o) in self.values.iter_mut().zip(other) {
            *v += o;
        }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.cols, self.rows)
    }

    /// Where a sample is, in paper px.
    pub fn position(&self, col: usize, row: usize) -> (f64, f64) {
        (
            self.origin.0 + col as f64 * self.step,
            self.origin.1 + row as f64 * self.step,
        )
    }

    pub fn sample(&self, col: usize, row: usize) -> f32 {
        self.values[row * self.cols + col]
    }

    /// The field at a point of the paper, between samples; clamped to the raster.
    pub fn at(&self, x: f64, y: f64) -> f64 {
        let fx = ((x - self.origin.0) / self.step).clamp(0.0, (self.cols - 1) as f64);
        let fy = ((y - self.origin.1) / self.step).clamp(0.0, (self.rows - 1) as f64);
        let (c, r) = (
            (fx as usize).min(self.cols - 2),
            (fy as usize).min(self.rows - 2),
        );
        let (u, v) = (fx - c as f64, fy - r as f64);
        let s = |c, r| f64::from(self.sample(c, r));
        let top = s(c, r) + (s(c + 1, r) - s(c, r)) * u;
        let bottom = s(c, r + 1) + (s(c + 1, r + 1) - s(c, r + 1)) * u;
        top + (bottom - top) * v
    }

    /// A field worked from this one and another on the same grid, sample by sample. A NaN
    /// leaves a hole that no line crosses.
    pub fn zip(&self, other: &Self, f: impl Fn(f32, f32) -> f32) -> Self {
        debug_assert_eq!(self.size(), other.size());
        Self {
            values: self
                .values
                .iter()
                .zip(&other.values)
                .map(|(&a, &b)| f(a, b))
                .collect(),
            ..*self
        }
    }

    /// Every other sample: a quarter of the work for a line that needs no finer, as the ones
    /// well off the edge don't.
    pub fn halved(&self) -> Self {
        let (cols, rows) = (self.cols.div_ceil(2), self.rows.div_ceil(2));
        Self {
            cols,
            rows,
            step: self.step * 2.0,
            values: (0..cols * rows)
                .map(|i| self.sample(2 * (i % cols), 2 * (i / cols)))
                .collect(),
            ..*self
        }
    }

    /// The true distance to `line`, negative inside it, on this field's raster. A field's own
    /// values are bent wherever a hex's centre pushed them, which shows in a line far from the
    /// edge and not in the edge itself.
    pub fn from_line(&self, line: &[Path]) -> Self {
        let mut segments = Vec::new();
        for path in line {
            let p: Vec<Point> = path
                .points
                .chunks(2)
                .map(|c| (f64::from(c[0]), f64::from(c[1])))
                .collect();
            let sides = if path.closed { p.len() } else { p.len() - 1 };
            segments.extend((0..sides).map(|i| (p[i], p[(i + 1) % p.len()])));
        }
        Self {
            values: self.distances(&segments),
            ..*self
        }
    }

    /// Distance to the nearest of `segments` at every sample, negative where a ray to the left
    /// crosses them an odd number of times.
    fn distances(&self, segments: &[(Point, Point)]) -> Vec<f32> {
        const NONE: u32 = u32::MAX;
        let (cols, rows) = (self.cols, self.rows);
        let mut nearest = vec![NONE; cols * rows];
        let mut best = vec![f64::INFINITY; cols * rows];
        let mut crossings: Vec<Vec<f64>> = vec![Vec::new(); rows];
        let offer = |i: usize, s: u32, nearest: &mut [u32], best: &mut [f64]| {
            let (x, y) = self.position(i % cols, i / cols);
            let d = to_segment((x, y), segments[s as usize]);
            if d < best[i] {
                best[i] = d;
                nearest[i] = s;
            }
        };
        // exact beside the lines
        for (s, &(a, b)) in segments.iter().enumerate() {
            let cell = |v: f64, o: f64| (v - o) / self.step;
            let (x0, x1) = (cell(a.0, self.origin.0), cell(b.0, self.origin.0));
            let (y0, y1) = (cell(a.1, self.origin.1), cell(b.1, self.origin.1));
            let span = |lo: f64, hi: f64, n: usize| {
                let lo = (lo.floor() - 1.0).max(0.0) as usize;
                let hi = (hi.ceil() + 1.0).min(n as f64 - 1.0);
                (lo, hi)
            };
            let (c0, c1) = span(x0.min(x1), x0.max(x1), cols);
            let (r0, r1) = span(y0.min(y1), y0.max(y1), rows);
            if c1 >= 0.0 && r1 >= 0.0 {
                for r in r0..=r1 as usize {
                    for c in c0..=c1 as usize {
                        offer(r * cols + c, s as u32, &mut nearest, &mut best);
                    }
                }
            }
            let first = (y0.min(y1).ceil()).max(0.0) as usize;
            let mut r = first;
            while r < rows && (r as f64) < y0.max(y1) {
                let y = self.origin.1 + r as f64 * self.step;
                crossings[r].push(a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1));
                r += 1;
            }
        }
        // carried outwards: each sample tries the lines its neighbours are nearest to, in two
        // sweeps, so the cost doesn't grow with the distance
        for down in [true, false] {
            for step in 0..rows {
                let r = if down { step } else { rows - 1 - step };
                let from = if down {
                    r.checked_sub(1)
                } else {
                    Some(r + 1).filter(|&r| r < rows)
                };
                for c in 0..cols {
                    let i = r * cols + c;
                    let left = c.checked_sub(1).map(|c| r * cols + c);
                    let above = from.into_iter().flat_map(|f| {
                        (c.saturating_sub(1)..=(c + 1).min(cols - 1)).map(move |c| f * cols + c)
                    });
                    for j in left.into_iter().chain(above) {
                        let s = nearest[j];
                        if s != NONE && s != nearest[i] {
                            offer(i, s, &mut nearest, &mut best);
                        }
                    }
                }
                for c in (0..cols - 1).rev() {
                    let i = r * cols + c;
                    let s = nearest[i + 1];
                    if s != NONE && s != nearest[i] {
                        offer(i, s, &mut nearest, &mut best);
                    }
                }
            }
        }
        let mut out = vec![FAR; cols * rows];
        for (r, row) in crossings.iter_mut().enumerate() {
            row.sort_by(f64::total_cmp);
            let mut passed = 0;
            for c in 0..cols {
                let x = self.origin.0 + c as f64 * self.step;
                while passed < row.len() && row[passed] < x {
                    passed += 1;
                }
                let i = r * cols + c;
                let d = (best[i] as f32).min(FAR);
                out[i] = if passed % 2 == 1 { -d } else { d };
            }
        }
        out
    }

    /// The lines where the field is `level`. All are closed, the raster's edge counting as
    /// outside, unless the field has holes. Filled even-odd they are where it is under `level`.
    pub fn contours(&self, level: f64) -> Vec<Path> {
        let level = level as f32;
        // one ring of samples round the raster, far outside, closes every line
        let (w, h) = (self.cols + 2, self.rows + 2);
        let value = |c: usize, r: usize| {
            if c == 0 || r == 0 || c == w - 1 || r == h - 1 {
                FAR
            } else {
                self.sample(c - 1, r - 1) - level
            }
        };
        let values: Vec<f32> = (0..w * h).map(|i| value(i % w, i / w)).collect();
        // a crossing is named by the sample edge it is on: `2 * sample` rightwards, `+ 1` down
        let point = |edge: usize| -> Point {
            let i = edge / 2;
            let j = if edge.is_multiple_of(2) { i + 1 } else { i + w };
            let (a, b) = (f64::from(values[i]), f64::from(values[j]));
            let t = a / (a - b);
            let (mut c, mut r) = ((i % w) as f64 - 1.0, (i / w) as f64 - 1.0);
            if edge.is_multiple_of(2) {
                c += t;
            } else {
                r += t;
            }
            (self.origin.0 + c * self.step, self.origin.1 + r * self.step)
        };
        // each crossing joins at most two others
        let mut links = vec![[usize::MAX; 2]; 2 * w * h];
        let mut used = Vec::new();
        let mut join = |a: usize, b: usize| {
            for (from, to) in [(a, b), (b, a)] {
                if links[from][0] == usize::MAX {
                    links[from][0] = to;
                    used.push(from);
                } else {
                    links[from][1] = to;
                }
            }
        };
        for r in 0..h - 1 {
            for c in 0..w - 1 {
                let i = r * w + c;
                let corners = [values[i], values[i + 1], values[i + w + 1], values[i + w]];
                if corners.iter().any(|v| v.is_nan()) {
                    continue;
                }
                let inside = corners.map(|v| v < 0.0);
                // top, right, bottom, left
                let edges = [2 * i, 2 * (i + 1) + 1, 2 * (i + w), 2 * i + 1];
                let crossed: Vec<usize> = (0..4)
                    .filter(|&k| inside[k] != inside[(k + 1) % 4])
                    .collect();
                match crossed[..] {
                    [a, b] => join(edges[a], edges[b]),
                    [_, _, _, _] => {
                        // a saddle: the middle says which corners are joined
                        let middle = corners.iter().sum::<f32>() < 0.0;
                        if middle == inside[0] {
                            join(edges[0], edges[1]);
                            join(edges[2], edges[3]);
                        } else {
                            join(edges[3], edges[0]);
                            join(edges[1], edges[2]);
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut done = vec![false; links.len()];
        let mut out = Vec::new();
        // open lines first, from an end, then whatever is left is a loop
        let ends = used.iter().filter(|&&e| links[e][1] == usize::MAX);
        for &start in ends.chain(&used) {
            if done[start] {
                continue;
            }
            let closed = links[start][1] != usize::MAX;
            let mut points = Vec::new();
            let mut at = start;
            while at != usize::MAX && !done[at] {
                done[at] = true;
                points.push(point(at));
                at = links[at]
                    .into_iter()
                    .find(|&n| n != usize::MAX && !done[n])
                    .unwrap_or(usize::MAX);
            }
            let points = simplify(&points, closed);
            if points.len() >= if closed { 3 } else { 2 } {
                // tenths of a px keep the projection small
                let tenth = |v: f64| (v * 10.0).round() as f32 / 10.0;
                out.push(Path {
                    closed,
                    points: points
                        .iter()
                        .flat_map(|p| [tenth(p.0), tenth(p.1)])
                        .collect(),
                });
            }
        }
        out
    }
}

/// What a thread measuring a field made.
pub(crate) fn joined<T>(thread: std::thread::ScopedJoinHandle<'_, T>) -> T {
    thread
        .join()
        .unwrap_or_else(|e| std::panic::resume_unwind(e))
}

type Point = (f64, f64);

/// The wobble at every sample of `field`'s raster: seeded noise in paper space, so a line
/// wanders the same wherever and whenever it is drawn.
fn wobble(field: &Field, hand: Hand, seed: &str) -> Vec<f32> {
    noise_of(field, hand.octaves(), seed)
}

/// Noise at every sample, of octaves as (wavelength, amplitude) in paper px.
fn noise_of(field: &Field, octaves: &[(f64, f64)], seed: &str) -> Vec<f32> {
    let mut out = vec![0.0; field.values.len()];
    for (octave, &(wavelength, amplitude)) in octaves.iter().enumerate() {
        let noise = Perlin::new(&format!("{seed}:{octave}"));
        for (i, v) in out.iter_mut().enumerate() {
            let (x, y) = field.position(i % field.cols, i / field.cols);
            // 2D Perlin stays within about ±0.7, so this reaches about ±`amplitude`
            *v += (noise.noise_2d(x / wavelength, y / wavelength) * amplitude * 1.4) as f32;
        }
    }
    out
}

/// Which hexes count as in the set, over the box of hexes within `reach` of the paper.
pub(crate) struct Classes {
    q0: i64,
    r0: i64,
    nq: usize,
    inside: Vec<bool>,
}

impl Classes {
    /// The class rule. The hex of `set` that puts `h` in the set: `h` itself, or for a hex off
    /// the paper, its nearest hex on it, so a set painted to the edge runs off the sheet.
    pub(crate) fn stand_in(grid: Grid, set: &Hexes, h: (i64, i64)) -> Option<(i64, i64)> {
        if set.contains(&h) {
            return Some(h);
        }
        (!grid.on_paper(h))
            .then(|| grid.nearest_on_paper(h))
            .filter(|n| set.contains(n))
    }

    pub(crate) fn of(grid: Grid, set: &Hexes, reach: f64) -> Self {
        let (w, h) = grid.paper;
        let corners = [
            (-reach, -reach),
            (w + reach, -reach),
            (-reach, h + reach),
            (w + reach, h + reach),
        ]
        .map(|(x, y)| grid.hex_at(x, y));
        let q0 = corners.iter().map(|c| c.0).min().unwrap_or(0) - 1;
        let q1 = corners.iter().map(|c| c.0).max().unwrap_or(0) + 1;
        let r0 = corners.iter().map(|c| c.1).min().unwrap_or(0) - 1;
        let r1 = corners.iter().map(|c| c.1).max().unwrap_or(0) + 1;
        let (nq, nr) = ((q1 - q0 + 1) as usize, (r1 - r0 + 1) as usize);
        let mut out = Self {
            q0,
            r0,
            nq,
            inside: vec![false; nq * nr],
        };
        for i in 0..nq * nr {
            let n = out.hex(i);
            let (x, y) = grid.centre(n);
            let near = (-reach..=w + reach).contains(&x) && (-reach..=h + reach).contains(&y);
            out.inside[i] = near && Self::stand_in(grid, set, n).is_some();
        }
        out
    }

    fn hex(&self, i: usize) -> (i64, i64) {
        (
            self.q0 + (i % self.nq) as i64,
            self.r0 + (i / self.nq) as i64,
        )
    }

    fn index(&self, (q, r): (i64, i64)) -> Option<usize> {
        let (q, r) = (
            usize::try_from(q - self.q0).ok()?,
            usize::try_from(r - self.r0).ok()?,
        );
        (q < self.nq && r * self.nq + q < self.inside.len()).then(|| r * self.nq + q)
    }

    pub(crate) fn contains(&self, h: (i64, i64)) -> bool {
        self.index(h).is_some_and(|i| self.inside[i])
    }

    /// Every hex of the box, and whether it is in the set.
    pub(crate) fn iter(&self) -> impl Iterator<Item = ((i64, i64), bool)> + '_ {
        (0..self.inside.len()).map(|i| (self.hex(i), self.inside[i]))
    }

    /// The boundaries as closed loops through the midpoints of the hex edges and, between each
    /// two, the corner they share, `pulled` of the way to the straight line between them: 0 is
    /// the painted outline, and 1 leaves the corners out. Hexes meet three at a corner, so
    /// loops never touch.
    fn loops(&self, grid: Grid, pulled: f64) -> Vec<Vec<Point>> {
        let step = |n: (i64, i64), d: usize| (n.0 + NEIGHBOURS[d].0, n.1 + NEIGHBOURS[d].1);
        let mut done = vec![false; self.inside.len() * 6];
        let mut out = Vec::new();
        for i in (0..self.inside.len()).filter(|&i| self.inside[i]) {
            for d in 0..6 {
                let (mut at, mut side) = (self.hex(i), d);
                if self.contains(step(at, side)) {
                    continue;
                }
                let mut ring = Vec::new();
                // the corner after each midpoint
                let mut corners = Vec::new();
                while let Some(j) = self.index(at).filter(|&j| !done[j * 6 + side]) {
                    done[j * 6 + side] = true;
                    let (a, b) = (grid.centre(at), grid.centre(step(at, side)));
                    ring.push(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0));
                    // turn about the corner this edge shares with the next
                    let next = step(at, (side + 1) % 6);
                    let c = grid.centre(next);
                    corners.push(((a.0 + b.0 + c.0) / 3.0, (a.1 + b.1 + c.1) / 3.0));
                    if self.contains(next) {
                        at = next;
                        side = (side + 5) % 6;
                    } else {
                        side = (side + 1) % 6;
                    }
                }
                if ring.len() > 2 {
                    if pulled < 1.0 {
                        ring = with_corners(&ring, &corners, pulled);
                    }
                    out.push(ring);
                }
            }
        }
        out
    }
}

/// `ring`'s points with `corners[i]` after `ring[i]`, `pulled` of the way to the middle of
/// `ring[i]` and the next.
fn with_corners(ring: &[Point], corners: &[Point], pulled: f64) -> Vec<Point> {
    (0..ring.len())
        .flat_map(|i| {
            let (a, b, c) = (ring[i], ring[(i + 1) % ring.len()], corners[i]);
            let mix = |c: f64, m: f64| c + (m - c) * pulled;
            [
                a,
                (mix(c.0, (a.0 + b.0) / 2.0), mix(c.1, (a.1 + b.1) / 2.0)),
            ]
        })
        .collect()
}

/// A closed loop's points again, evenly spaced about `spacing` apart.
fn resample(ring: &[Point], spacing: f64) -> Vec<Point> {
    let side = |i: usize| {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        (b.0 - a.0).hypot(b.1 - a.1)
    };
    let length: f64 = (0..ring.len()).map(side).sum();
    let count = ((length / spacing).ceil() as usize).max(8);
    let (mut i, mut before) = (0, 0.0);
    (0..count)
        .map(|k| {
            let s = length * k as f64 / count as f64;
            while i + 1 < ring.len() && before + side(i) < s {
                before += side(i);
                i += 1;
            }
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let t = (s - before) / side(i);
            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
        })
        .collect()
}

/// An evenly spaced closed loop with its detail shorter than `cut` faded out: its Fourier
/// modes, each weighted by a Butterworth low pass. The centre and the first mode (an ellipse)
/// are always whole, which is what keeps a small island its size.
fn low_pass(ring: &[Point], cut: f64) -> Vec<Point> {
    let n = ring.len();
    let length: f64 = (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            (b.0 - a.0).hypot(b.1 - a.1)
        })
        .sum();
    // past 2.4 times the cut's frequency a mode keeps under a thousandth
    let modes = ((2.4 * length / cut).ceil() as usize).clamp(1, (n - 1) / 2);
    let turn: Vec<(f64, f64)> = (0..n)
        .map(|i| (TAU * i as f64 / n as f64).sin_cos())
        .collect();
    let mean = |f: fn(&Point) -> f64| ring.iter().map(f).sum::<f64>() / n as f64;
    let mut out = vec![(mean(|p| p.0), mean(|p| p.1)); n];
    for k in 1..=modes {
        let weight = if k == 1 {
            1.0
        } else {
            1.0 / (1.0 + (k as f64 * cut / length).powi(ORDER))
        };
        let mut sum = [0.0; 4];
        for (i, p) in ring.iter().enumerate() {
            let (sin, cos) = turn[i * k % n];
            sum[0] += p.0 * cos;
            sum[1] += p.0 * sin;
            sum[2] += p.1 * cos;
            sum[3] += p.1 * sin;
        }
        let scale = 2.0 * weight / n as f64;
        for (i, p) in out.iter_mut().enumerate() {
            let (sin, cos) = turn[i * k % n];
            p.0 += scale * (sum[0] * cos + sum[1] * sin);
            p.1 += scale * (sum[2] * cos + sum[3] * sin);
        }
    }
    out
}

fn to_segment(p: Point, (a, b): (Point, Point)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (x, y) = (p.0 - a.0 - t * dx, p.1 - a.1 - t * dy);
    (x * x + y * y).sqrt()
}

/// Douglas-Peucker: drops points that are within `TOLERANCE` of the line without them.
fn simplify(points: &[Point], closed: bool) -> Vec<Point> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut line = points.to_vec();
    if closed {
        line.push(points[0]);
    }
    let mut keep = vec![false; line.len()];
    keep[0] = true;
    keep[line.len() - 1] = true;
    let mut spans = vec![(0, line.len() - 1)];
    while let Some((a, b)) = spans.pop() {
        let far = (a + 1..b)
            .map(|i| (to_segment(line[i], (line[a], line[b])), i))
            .max_by(|x, y| x.0.total_cmp(&y.0));
        if let Some((d, i)) = far {
            if d > TOLERANCE {
                keep[i] = true;
                spans.push((a, i));
                spans.push((i, b));
            }
        }
    }
    if closed {
        keep[line.len() - 1] = false;
    }
    line.into_iter()
        .zip(keep)
        .filter_map(|(p, k)| k.then_some(p))
        .collect()
}
