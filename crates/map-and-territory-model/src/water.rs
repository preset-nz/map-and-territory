//! A terrain edge's water marks (epic 41 story 3): broken wavy rows across a flooded floor, and
//! a few single marks on the water outside the wall. Both are fixed to the paper, so a mark
//! stays where it is when the floor changes somewhere else.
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
/// Between a mark's points, in paper px.
const EVERY: f64 = 3.0;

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

/// The rows across `water`, the floor's flooded hexes. `wall` is the signed distance to the
/// wall's line, negative inside, and `names` where each floor hex's name sits.
pub(crate) fn rows(
    wall: &Field,
    grid: Grid,
    water: &Hexes,
    names: &BTreeMap<(i64, i64), (f64, f64)>,
    seed: &str,
) -> Vec<Path> {
    let size = grid.size;
    let mut out = Vec::new();
    if water.is_empty() {
        return out;
    }
    let (mut low, mut high) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for &h in water {
        let (x, y) = grid.centre(h);
        low = (low.0.min(x), low.1.min(y));
        high = (high.0.max(x), high.1.max(y));
    }
    let right = (high.0 + size).min(grid.paper.0);
    let top = (low.1 - size).max(0.0);
    let bottom = (high.1 + size).min(grid.paper.1);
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
                let hex = grid.hex_at(x, y);
                let named = names.get(&hex).is_some_and(|n| {
                    (x - n.0).abs() < ROOM.0 * size && (y - n.1).abs() < ROOM.1 * size
                });
                if x >= 0.0
                    && x <= right
                    && !named
                    && water.contains(&hex)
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

/// The single marks on `water`, the water outside the wall, none within `clear` paper px of the
/// wall's line.
pub(crate) fn strays(wall: &Field, grid: Grid, water: &Hexes, clear: f64, seed: &str) -> Vec<Path> {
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
