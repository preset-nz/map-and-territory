//! Cliff hachures (epic 36): short tapered strokes down the slope of a field to its edge, where
//! the land behind the edge is the cliff terrain. Thick at the top, thin at the water.
//!
//! Seeds are where the edge crosses lines fixed to the paper, so a stroke stays where it is when
//! the coast changes somewhere else. Each stroke is then kept only if it is `CLOSEST` or more
//! from every other along its whole length, which is what stops them fanning round a sharp
//! point and crowding into an inside corner.
//!
//! All lengths are in hex radii.
//!
//! A terrain edge's wall (epic 41) is hachured from the same seeds, the other way about: all
//! round, the thick end on the line and the thin end out in the rock.

use super::field::{Classes, Field, Grid, NEIGHBOURS};
use super::hatch::fnv1a64;

/// Between the paper's seed lines. An edge crosses them this far to 1.4 times this apart.
const PITCH: f64 = 0.24;
/// How far a seed line strays from its place, as a share of `PITCH`.
const JITTER: f64 = 0.16;
/// No two strokes come nearer than this, anywhere along them.
pub(crate) const CLOSEST: f64 = 0.17;
/// A stroke's length in full light and in full shade.
const LENGTH: (f64, f64) = (0.42, 0.82);
/// The width of its thick end, the same way.
const WIDTH: (f64, f64) = (0.1, 0.19);
/// Where a crowded stroke is cut shorter from the top, the shortest it is left, as a share.
const CUT: [f64; 3] = [1.0, 0.7, 0.45];
/// A stroke dies away towards a run's end: its share of full size beside a beach, and how far
/// from the beach's nearest hex centre it starts to grow and reaches full size.
const ENDS: f64 = 0.3;
const GROWS: (f64, f64) = (0.9, 2.8);
/// How far behind the edge the hex is looked for that says what the land there is.
const BEHIND: f64 = 0.7;
/// A wall's stroke from the line's middle, before its light and its own length.
const ROCK: f64 = 0.82;
/// What the light makes of `ROCK`, facing the sun and facing away.
const ROCK_LIGHT: (f64, f64) = (0.8, 1.15);
/// A stroke's own share of that, the least and the most. Most are near the least.
const ROCK_OWN: (f64, f64) = (0.85, 1.5);
/// The longest and shortest a wall's stroke is left: the longest stays inside the band.
pub(crate) const ROCK_MOST: f64 = 1.02;
const ROCK_LEAST: f64 = 0.35;
/// No two of a wall's strokes come nearer than this: sparser than a cliff's.
pub(crate) const ROCK_APART: f64 = 0.23;
/// The width of its thick end, facing the sun and facing away.
const ROCK_WIDTH: (f64, f64) = (0.14, 0.21);
/// How much of its length a point of a stroke keeps clear of every wall: less, and it is
/// running along a wall or at the one across a corner.
const ROCK_CLEAR: f64 = 0.7;
/// The sun's bearing is 270, due west: this points towards it on the paper.
const SUN: (f64, f64) = (-1.0, 0.0);

/// The numbers to a stroke: the thick end's middle `x, y`, the thin end `x, y`, the width.
pub(crate) const STRIDE: usize = 5;

struct Seed {
    foot: (f64, f64),
    /// Towards the water, one long.
    down: (f64, f64),
    /// Its seed line's own number: what varies its length, and who goes first.
    hash: u64,
}

/// The strokes along the edge of `edge` (its zero line) behind which the land is in `cliff`.
/// `land` is every dry hex, the cliff's among them.
pub(crate) fn hachures(
    edge: &Field,
    grid: Grid,
    land: &Classes,
    cliff: &Classes,
    seed: &str,
) -> Vec<f32> {
    let size = grid.size;
    let seeds = in_turn(edge, grid, cliff, seed);
    let mut kept: Vec<((f64, f64), (f64, f64))> = Vec::new();
    let mut out = Vec::new();
    for s in seeds {
        let (foot, down) = (s.foot, s.down);
        let behind = (
            foot.0 - down.0 * BEHIND * size,
            foot.1 - down.1 * BEHIND * size,
        );
        let Some(inland) = inland(grid, land, behind) else {
            continue;
        };
        if !cliff.contains(inland) {
            continue;
        }
        let shade = shade(down);
        let full = ENDS + (1.0 - ENDS) * from_beach(grid, land, cliff, foot);
        let own = 0.75 + 0.5 * ((s.hash >> 8) % 1000) as f64 / 1000.0;
        let length = (LENGTH.0 + (LENGTH.1 - LENGTH.0) * shade) * full * own * size;
        let width = (WIDTH.0 + (WIDTH.1 - WIDTH.0) * shade) * full * size;
        for cut in CUT {
            let top = (
                foot.0 - down.0 * length * cut,
                foot.1 - down.1 * length * cut,
            );
            if push(&mut kept, (top, foot), CLOSEST * size) {
                out.extend(stroke(top, foot, width * cut.sqrt()));
                break;
            }
        }
    }
    out
}

/// The strokes outward from the whole of a wall, the zero line of `edge`, round `floor`.
/// `open` is the true distance to that line. A stroke that would come near another stretch of
/// wall, as in an inside corner, or near another stroke, is cut shorter from its thin end, or
/// left out.
pub(crate) fn rock(
    edge: &Field,
    open: &Field,
    grid: Grid,
    floor: &Classes,
    seed: &str,
) -> Vec<f32> {
    let size = grid.size;
    let mut kept: Vec<((f64, f64), (f64, f64))> = Vec::new();
    let mut out = Vec::new();
    for s in in_turn(edge, grid, floor, seed) {
        let (foot, down) = (s.foot, s.down);
        let along = |t: f64| (foot.0 + down.0 * t, foot.1 + down.1 * t);
        let shade = shade(down);
        let own = ((s.hash >> 8) % 1000) as f64 / 1000.0;
        let own = ROCK_OWN.0 + (ROCK_OWN.1 - ROCK_OWN.0) * own.powi(3);
        let light = ROCK_LIGHT.0 + (ROCK_LIGHT.1 - ROCK_LIGHT.0) * shade;
        let wanted = (ROCK * light * own).min(ROCK_MOST) * size;
        // as far as it stays clear, walked in steps
        let step = 0.1 * size;
        let mut length = 0.0;
        while length < wanted {
            let next = (length + step).min(wanted);
            let (x, y) = along(next);
            if next > 0.3 * size && open.at(x, y) < ROCK_CLEAR * next {
                break;
            }
            length = next;
        }
        let width = (ROCK_WIDTH.0 + (ROCK_WIDTH.1 - ROCK_WIDTH.0) * shade) * size;
        for cut in CUT {
            if length * cut < ROCK_LEAST * size {
                break;
            }
            if push(&mut kept, (foot, along(length * cut)), ROCK_APART * size) {
                out.extend(stroke(foot, along(length * cut), width * cut.sqrt()));
                break;
            }
        }
    }
    out
}

/// The seeds in the order they take their places: a fixed one, so the same strokes give way
/// every time.
fn in_turn(edge: &Field, grid: Grid, near: &Classes, seed: &str) -> Vec<Seed> {
    let mut seeds = seeds(edge, grid, near, seed);
    seeds.sort_by_key(|s| {
        let (x, y) = s.foot;
        (s.hash, x.to_bits(), y.to_bits())
    });
    seeds
}

/// 0 facing the sun, 1 facing away.
fn shade(down: (f64, f64)) -> f64 {
    (1.0 - (down.0 * SUN.0 + down.1 * SUN.1)) / 2.0
}

/// Keeps a stroke that is `gap` paper px or more from every one kept so far.
fn push(kept: &mut Vec<Segment>, stroke: Segment, gap: f64) -> bool {
    let clear = kept.iter().all(|&other| apart(stroke, other) >= gap);
    if clear {
        kept.push(stroke);
    }
    clear
}

/// A stroke's numbers, to a tenth of a paper px.
fn stroke(thick: (f64, f64), thin: (f64, f64), width: f64) -> [f32; STRIDE] {
    [thick.0, thick.1, thin.0, thin.1, width].map(|v| (v * 10.0).round() as f32 / 10.0)
}

/// Where the edge crosses the seed lines, near a cliff hex on the paper.
fn seeds(edge: &Field, grid: Grid, cliff: &Classes, seed: &str) -> Vec<Seed> {
    /// Between the samples down a seed line, in paper px.
    const LOOK: f64 = 3.0;
    let size = grid.size;
    let reach = 1.6 * size;
    // the box of the cliff hexes, cut to the paper
    let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for (h, inside) in cliff.iter() {
        if !inside {
            continue;
        }
        let (x, y) = grid.centre(h);
        lo = (lo.0.min(x - reach), lo.1.min(y - reach));
        hi = (hi.0.max(x + reach), hi.1.max(y + reach));
    }
    let lo = (lo.0.max(-size), lo.1.max(-size));
    let hi = (hi.0.min(grid.paper.0 + size), hi.1.min(grid.paper.1 + size));
    let pitch = PITCH * size;
    let mut out = Vec::new();
    // lines down the paper find the edges that run across it, and the other way about
    for down_the_paper in [true, false] {
        let swap = |(a, b): (f64, f64)| if down_the_paper { (a, b) } else { (b, a) };
        let (lo, hi) = (swap(lo), swap(hi));
        if lo.0 > hi.0 || lo.1 > hi.1 {
            continue;
        }
        for k in (lo.0 / pitch).ceil() as i64..=(hi.0 / pitch).floor() as i64 {
            let hash = fnv1a64(&format!("{seed}:{down_the_paper}:{k}"));
            let stray = ((hash % 1000) as f64 / 500.0 - 1.0) * JITTER;
            let across = (k as f64 + stray) * pitch;
            let value = |along: f64| {
                let (x, y) = swap((across, along));
                edge.at(x, y)
            };
            let mut along = (lo.1 / LOOK).floor() * LOOK;
            let mut was = value(along);
            while along < hi.1 {
                let next = value(along + LOOK);
                if (was < 0.0) != (next < 0.0) {
                    let at = along + LOOK * was / (was - next);
                    let foot = swap((across, at));
                    let slope = (
                        edge.at(foot.0 + LOOK, foot.1) - edge.at(foot.0 - LOOK, foot.1),
                        edge.at(foot.0, foot.1 + LOOK) - edge.at(foot.0, foot.1 - LOOK),
                    );
                    let steep = slope.0.hypot(slope.1);
                    let mostly = if down_the_paper {
                        slope.1.abs() >= slope.0.abs()
                    } else {
                        slope.0.abs() > slope.1.abs()
                    };
                    if mostly && steep > 1e-6 {
                        out.push(Seed {
                            foot,
                            down: (slope.0 / steep, slope.1 / steep),
                            hash: fnv1a64(&format!("{hash}:{}", (at / (3.0 * size)).floor())),
                        });
                    }
                }
                was = next;
                along += LOOK;
            }
        }
    }
    out
}

/// The dry hex a point is in, else the nearest one beside it.
fn inland(grid: Grid, land: &Classes, at: (f64, f64)) -> Option<(i64, i64)> {
    let here = grid.hex_at(at.0, at.1);
    if land.contains(here) {
        return Some(here);
    }
    let far = |h| {
        let (x, y) = grid.centre(h);
        (x - at.0).hypot(y - at.1)
    };
    NEIGHBOURS
        .iter()
        .map(|d| (here.0 + d.0, here.1 + d.1))
        .filter(|&h| land.contains(h))
        .min_by(|&a, &b| far(a).total_cmp(&far(b)))
}

/// 0 beside a beach, 1 well along a cliff: by the nearest coastal land that is not cliff. Land
/// behind the cliff is no beach, so it has to have water beside it.
fn from_beach(grid: Grid, land: &Classes, cliff: &Classes, at: (f64, f64)) -> f64 {
    let (q, r) = grid.hex_at(at.0, at.1);
    let mut nearest = f64::MAX;
    for dq in -2..=2i64 {
        for dr in (-2 - dq).max(-2)..=(2 - dq).min(2) {
            let h = (q + dq, r + dr);
            let beach = land.contains(h)
                && !cliff.contains(h)
                && NEIGHBOURS
                    .iter()
                    .any(|d| !land.contains((h.0 + d.0, h.1 + d.1)));
            if beach {
                let (x, y) = grid.centre(h);
                nearest = nearest.min((x - at.0).hypot(y - at.1));
            }
        }
    }
    let t = ((nearest / grid.size - GROWS.0) / (GROWS.1 - GROWS.0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

type Segment = ((f64, f64), (f64, f64));

/// The nearest two segments come to each other.
pub(crate) fn apart(a: Segment, b: Segment) -> f64 {
    let turn = |o: (f64, f64), p: (f64, f64), q: (f64, f64)| {
        (p.0 - o.0) * (q.1 - o.1) - (p.1 - o.1) * (q.0 - o.0)
    };
    if turn(a.0, a.1, b.0) * turn(a.0, a.1, b.1) < 0.0
        && turn(b.0, b.1, a.0) * turn(b.0, b.1, a.1) < 0.0
    {
        return 0.0;
    }
    let to = |p: (f64, f64), (s, e): Segment| {
        let (dx, dy) = (e.0 - s.0, e.1 - s.1);
        let t =
            (((p.0 - s.0) * dx + (p.1 - s.1) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
        (p.0 - s.0 - dx * t).hypot(p.1 - s.1 - dy * t)
    };
    to(a.0, b).min(to(a.1, b)).min(to(b.0, a)).min(to(b.1, a))
}
