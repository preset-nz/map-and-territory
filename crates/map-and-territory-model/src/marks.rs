//! What a terrain edge draws on the terrains it reads (epic 41 story 3, disco-12): each one's
//! symbol all across its floor inside the wall, and a few outside. All are fixed to the paper,
//! so a mark stays where it is when the floor changes somewhere else.
//!
//! All lengths are in hex radii.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use super::field::{Field, Grid, Hexes, Path};
use super::hatch::fnv1a64;

/// Between a flooded floor's rows, the length of one wave on them and its height either side.
const ROW: f64 = 0.62;
const WAVE: f64 = 1.1;
const AMP: f64 = 0.09;
/// A row is broken into dashes: a dash's length and the gap after it, the least and the most.
const DASH: (f64, f64) = (0.55, 0.95);
const GAP: (f64, f64) = (0.45, 0.85);
/// The shortest piece of a dash that is kept where the wall or a name cuts it.
const STUB: f64 = 0.35;
/// How far a floor's mark keeps inside the wall's middle line.
const KEEP_IN: f64 = 0.26;
/// The room round a hex's name that the rows leave, half its width and height.
const ROOM: (f64, f64) = (0.36, 0.22);
/// The paper is cut into cells this wide and high, each holding one mark outside or none.
const CELL: (f64, f64) = (3.2, 2.6);
/// How many cells in a hundred stay empty, and how many of the rest get a second mark.
const EMPTY: f64 = 40.0;
const PAIRED: f64 = 40.0;
/// A single mark's length, the least and the most, and its height either side.
const STRAY: (f64, f64) = (0.7, 1.4);
const STRAY_AMP: f64 = 0.11;
/// How far a mark outside keeps beyond the band.
const KEEP_OUT: f64 = 0.2;
/// A stone's radius, the least and the most, a dot's length, which the round
/// pen makes a dot, and a tuft's height.
const STONE: (f64, f64) = (0.13, 0.26);
const DOT: f64 = 0.012;
const TUFT: (f64, f64) = (0.3, 0.44);
/// The room a stone, a dot or a tuft needs, against its own size.
const ROUND_IT: f64 = 1.3;
/// Between a mark's points, in paper px.
const EVERY: f64 = 3.0;

/// A terrain's symbol. A type the setting doesn't give one to has none, but for water's waves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Symbol {
    None,
    Waves,
    Stones,
    Dots,
    Tufts,
}

impl Symbol {
    /// The symbol `stored` on a terrain, one of `kinds::SYMBOLS`, or its base type's.
    pub(crate) fn of(stored: Option<&str>, base: &str) -> Self {
        match stored {
            Some("waves") => Symbol::Waves,
            Some("stones") => Symbol::Stones,
            Some("dots") => Symbol::Dots,
            Some("tufts") => Symbol::Tufts,
            None if base == "water" => Symbol::Waves,
            _ => Symbol::None,
        }
    }

    /// How a floor is strewn with it: the side of the cells the paper is cut into, each with
    /// one or none, and how many in a hundred stay empty. Waves run in rows instead.
    fn strewn(self) -> Option<(f64, f64)> {
        match self {
            Symbol::None | Symbol::Waves => None,
            Symbol::Stones => Some((0.74, 40.0)),
            Symbol::Dots => Some((0.34, 25.0)),
            Symbol::Tufts => Some((0.9, 30.0)),
        }
    }

    /// One of them at `x`, `y`, as its lines. `roll` gives a share for a word.
    fn stamp(self, x: f64, y: f64, size: f64, roll: &dyn Fn(&str) -> f64) -> Vec<Path> {
        // a loop round the middle, `lump` its unevenness and `flat` its height to its width
        let round = |radius: f64, corners: usize, lump: f64, flat: f64| {
            let turn = roll("turn") * TAU;
            let points: Vec<(f64, f64)> = (0..corners)
                .map(|i| {
                    let a = turn + TAU * i as f64 / corners as f64;
                    let r = radius * (1.0 - lump * roll(&format!("corner:{i}")));
                    (x + r * a.cos(), y + r * flat * a.sin())
                })
                .collect();
            Path {
                closed: true,
                ..open_path(&points)
            }
        };
        match self {
            Symbol::None | Symbol::Waves => Vec::new(),
            Symbol::Stones => {
                let radius = between(STONE, roll("big").powi(2)) * size;
                vec![round(radius, 7, 0.3, 0.72)]
            }
            Symbol::Dots => vec![open_path(&[(x, y), (x + DOT * size, y)])],
            Symbol::Tufts => {
                let tall = between(TUFT, roll("tall")) * size;
                [(-0.75, 0.7), (0.05, 1.0), (0.8, 0.75)]
                    .iter()
                    .map(|&(lean, long)| {
                        let foot = x + lean * 0.3 * tall;
                        let bend = |t: f64| foot + lean * 0.5 * tall * t * t;
                        let up = |t: f64| y + (0.5 - long * t) * tall;
                        open_path(&[0.0, 0.5, 1.0].map(|t| (bend(t), up(t))))
                    })
                    .collect()
            }
        }
    }
}

/// `symbol` all across `hexes`, the floor painted with it. `wall` is the signed distance to the
/// wall's line, negative inside, and `names` where each floor hex's name sits.
pub(crate) fn across(
    symbol: Symbol,
    wall: &Field,
    grid: Grid,
    hexes: &Hexes,
    names: &BTreeMap<(i64, i64), (f64, f64)>,
    seed: &str,
) -> Vec<Path> {
    if symbol == Symbol::Waves {
        return rows(wall, grid, hexes, names, seed);
    }
    let (Some((cell, empty)), Some((low, high))) = (symbol.strewn(), bounds(grid, hexes)) else {
        return Vec::new();
    };
    let side = cell * grid.size;
    let cells = |from: f64, to: f64| (from / side).floor() as i64..=(to / side).ceil() as i64;
    let mut out = Vec::new();
    for row in cells(low.1, high.1) {
        for col in cells(low.0, high.0) {
            let roll = |what: &str| share(&format!("{seed}:{symbol:?}:{what}:{col}:{row}"));
            if roll("empty") * 100.0 < empty {
                continue;
            }
            // inside its own cell, so two rarely touch
            let x = (col as f64 + 0.25 + 0.5 * roll("x")) * side;
            let y = (row as f64 + 0.25 + 0.5 * roll("y")) * side;
            let stamp = symbol.stamp(x, y, grid.size, &roll);
            if fits(&stamp, (x, y), grid, hexes, |x, y| {
                wall.at(x, y) <= -KEEP_IN * grid.size && !named(names, grid, x, y)
            }) {
                out.extend(stamp);
            }
        }
    }
    out
}

/// A few of `symbol` on `hexes`, those painted with it outside the wall, none within `clear`
/// paper px of the wall's line.
pub(crate) fn strays(
    symbol: Symbol,
    wall: &Field,
    grid: Grid,
    hexes: &Hexes,
    clear: f64,
    seed: &str,
) -> Vec<Path> {
    if symbol == Symbol::Waves {
        return single_waves(wall, grid, hexes, clear, seed);
    }
    let mut out = Vec::new();
    if symbol.strewn().is_none() || hexes.is_empty() {
        return out;
    }
    let size = grid.size;
    let (wide, high) = (CELL.0 * size, CELL.1 * size);
    let clear = clear + KEEP_OUT * size;
    for row in 0..(grid.paper.1 / high).ceil() as i64 {
        for col in 0..(grid.paper.0 / wide).ceil() as i64 {
            let of = |what: &str| share(&format!("{seed}:{symbol:?}:out:{what}:{col}:{row}"));
            if of("empty") * 100.0 < EMPTY {
                continue;
            }
            let x = (col as f64 + 0.15 + 0.6 * of("x")) * wide;
            let y = (row as f64 + 0.15 + 0.6 * of("y")) * high;
            // a small group, spread along the ground
            for n in 0..1 + (of("many") * 3.0) as usize {
                let roll = |what: &str| of(&format!("{n}:{what}"));
                let x = x + (n as f64 * 0.5 + 0.12 * roll("by")) * size;
                let y = y + 0.3 * roll("down") * size;
                let stamp = symbol.stamp(x, y, size, &roll);
                if fits(&stamp, (x, y), grid, hexes, |x, y| wall.at(x, y) >= clear) {
                    out.extend(stamp);
                }
            }
        }
    }
    out
}

/// Whether every point of `stamp`, drawn round `at`, is on the paper, on `hexes` and where `may`
/// allows. A little room is kept round it, for its curves bulge between their points.
fn fits(
    stamp: &[Path],
    at: (f64, f64),
    grid: Grid,
    hexes: &Hexes,
    may: impl Fn(f64, f64) -> bool,
) -> bool {
    stamp.iter().flat_map(|p| p.points.chunks(2)).all(|p| {
        let out = |p: f32, at: f64| at + (f64::from(p) - at) * ROUND_IT;
        let (x, y) = (out(p[0], at.0), out(p[1], at.1));
        (0.0..=grid.paper.0).contains(&x)
            && (0.0..=grid.paper.1).contains(&y)
            && hexes.contains(&grid.hex_at(x, y))
            && may(x, y)
    })
}

/// Whether a hex's name covers this point.
fn named(names: &BTreeMap<(i64, i64), (f64, f64)>, grid: Grid, x: f64, y: f64) -> bool {
    names.get(&grid.hex_at(x, y)).is_some_and(|n| {
        (x - n.0).abs() < ROOM.0 * grid.size && (y - n.1).abs() < ROOM.1 * grid.size
    })
}

/// The box round `hexes`, kept to the paper, by its low and high corners. None without any.
fn bounds(grid: Grid, hexes: &Hexes) -> Option<((f64, f64), (f64, f64))> {
    let size = grid.size;
    let corners = hexes.iter().map(|&h| grid.centre(h));
    let (low, high) = corners.map(|c| (c, c)).reduce(|(low, high), (c, _)| {
        (
            (low.0.min(c.0), low.1.min(c.1)),
            (high.0.max(c.0), high.1.max(c.1)),
        )
    })?;
    Some((
        ((low.0 - size).max(0.0), (low.1 - size).max(0.0)),
        (
            (high.0 + size).min(grid.paper.0),
            (high.1 + size).min(grid.paper.1),
        ),
    ))
}

/// A share from 0 to 1, the same for the same words.
fn share(of: &str) -> f64 {
    // FNV alone barely moves its high bits between neighbouring words
    let mut h = fnv1a64(of);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((h ^ (h >> 31)) >> 40) as f64 / f64::from(1u32 << 24)
}

fn between((least, most): (f64, f64), at: f64) -> f64 {
    least + (most - least) * at
}

fn open_path(points: &[(f64, f64)]) -> Path {
    Path {
        closed: false,
        points: points
            .iter()
            .flat_map(|p| [p.0 as f32, p.1 as f32])
            .collect(),
    }
}

/// The rows of waves across `water`, as [`across`] draws them.
fn rows(
    wall: &Field,
    grid: Grid,
    water: &Hexes,
    names: &BTreeMap<(i64, i64), (f64, f64)>,
    seed: &str,
) -> Vec<Path> {
    let size = grid.size;
    let mut out = Vec::new();
    let Some(((_, top), (right, bottom))) = bounds(grid, water) else {
        return out;
    };
    let gap = ROW * size;
    for row in (top / gap).ceil() as i64..=(bottom / gap).floor() as i64 {
        let base = row as f64 * gap;
        let phase = share(&format!("{seed}:row:{row}")) * TAU;
        // the dashes run from the paper's edge, so none moves when the floor does
        let mut from = -share(&format!("{seed}:start:{row}")) * DASH.1 * size;
        let mut n = 0;
        while from < right {
            let roll = |what: &str| share(&format!("{seed}:{what}:{row}:{n}"));
            let to = from + between(DASH, roll("dash")) * size;
            let mut dash: Vec<(f64, f64)> = Vec::new();
            let mut end = |dash: &mut Vec<(f64, f64)>| {
                if dash.last().is_some_and(|b| b.0 - dash[0].0 >= STUB * size) {
                    out.push(open_path(dash));
                }
                dash.clear();
            };
            let steps = ((to - from) / EVERY).ceil() as usize;
            for k in 0..=steps {
                let x = from + (to - from) * k as f64 / steps as f64;
                let y = base + AMP * size * (TAU * x / (WAVE * size) + phase).sin();
                if x >= 0.0
                    && x <= right
                    && !named(names, grid, x, y)
                    && water.contains(&grid.hex_at(x, y))
                    && wall.at(x, y) <= -KEEP_IN * size
                {
                    dash.push((x, y));
                } else {
                    end(&mut dash);
                }
            }
            end(&mut dash);
            from = to + between(GAP, roll("gap")) * size;
            n += 1;
        }
    }
    out
}

/// The single waves on `water`, as [`strays`] draws them.
fn single_waves(wall: &Field, grid: Grid, water: &Hexes, clear: f64, seed: &str) -> Vec<Path> {
    let size = grid.size;
    let mut out = Vec::new();
    if water.is_empty() {
        return out;
    }
    let (wide, high) = (CELL.0 * size, CELL.1 * size);
    let clear = clear + KEEP_OUT * size;
    for row in 0..(grid.paper.1 / high).ceil() as i64 {
        for col in 0..(grid.paper.0 / wide).ceil() as i64 {
            let roll = |what: &str| share(&format!("{seed}:{what}:{col}:{row}"));
            if roll("empty") * 100.0 < EMPTY {
                continue;
            }
            let mut mark = |x: f64, y: f64, long: f64| {
                let steps = (long / EVERY).ceil().max(4.0) as usize;
                let points: Vec<(f64, f64)> = (0..=steps)
                    .map(|i| {
                        let t = i as f64 / steps as f64;
                        // a wave and a half, dying away at its ends
                        let lift = (TAU * 1.5 * t).sin() * (0.5 + 0.5 * (TAU * t / 2.0).sin());
                        (x + long * t, y - STRAY_AMP * size * lift)
                    })
                    .collect();
                let fits = points.iter().all(|&(x, y)| {
                    (0.0..=grid.paper.0).contains(&x)
                        && (0.0..=grid.paper.1).contains(&y)
                        && water.contains(&grid.hex_at(x, y))
                        && wall.at(x, y) >= clear
                });
                if fits {
                    out.push(open_path(&points));
                }
            };
            let x = (col as f64 + 0.7 * roll("x")) * wide;
            let y = (row as f64 + 0.15 + 0.7 * roll("y")) * high;
            let long = between(STRAY, roll("long")) * size;
            mark(x, y, long);
            if roll("pair") * 100.0 < PAIRED {
                mark(
                    x + long * (0.2 + 0.5 * roll("by")),
                    y + 0.34 * size,
                    long * 0.65,
                );
            }
        }
    }
    out
}
