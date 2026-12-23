//! The field and its lines (epic 36 story 1). `coast_timing` and `coast_pictures` are ignored:
//! the first is a measurement, the second writes SVG to look at.

use std::fmt::Write as _;
use std::time::Instant;

use super::field::{Field, Grid, Hand, Hexes, Path, LOOSENESS};

const SIZE: f64 = 24.0;

/// A 16:10 map at hex size 24.
fn grid(flat: bool) -> Grid {
    Grid {
        size: SIZE,
        flat,
        paper: (1200.0, 750.0),
    }
}

/// A grid for each hex orientation.
fn both() -> [Grid; 2] {
    [grid(false), grid(true)]
}

/// The hex in the middle of the paper.
const MIDDLE: (i64, i64) = (0, 0);
const RING: [(i64, i64); 6] = [(1, 0), (1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1)];

fn set(hexes: &[(i64, i64)]) -> Hexes {
    hexes.iter().copied().collect()
}

/// Every hex whose centre the test accepts.
fn hexes_where(grid: Grid, take: impl Fn(f64, f64) -> bool) -> Hexes {
    let mut out = Hexes::new();
    for q in -60..=60 {
        for r in -60..=60 {
            let (x, y) = grid.centre((q, r));
            let near = (-200.0..grid.paper.0 + 200.0).contains(&x)
                && (-200.0..grid.paper.1 + 200.0).contains(&y);
            if near && take(x, y) {
                out.insert((q, r));
            }
        }
    }
    out
}

/// The lines that reach the paper: the raster's own closing lines don't.
fn on_paper(grid: Grid, paths: &[Path]) -> Vec<&Path> {
    paths
        .iter()
        .filter(|p| {
            p.points.chunks(2).any(|c| {
                (0.0..grid.paper.0 as f32).contains(&c[0])
                    && (0.0..grid.paper.1 as f32).contains(&c[1])
            })
        })
        .collect()
}

fn clean(grid: Grid, hexes: &Hexes) -> Field {
    Field::of(grid, hexes, Hand::Clean, "seed", LOOSENESS)
}

/// The area inside a closed path.
fn area(p: &Path) -> f64 {
    let pts: Vec<_> = p.points.chunks(2).collect();
    (0..pts.len())
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            f64::from(a[0]) * f64::from(b[1]) - f64::from(b[0]) * f64::from(a[1])
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

fn hex_area() -> f64 {
    1.5 * 3f64.sqrt() * SIZE * SIZE
}

#[test]
fn a_hex_is_found_at_its_centre() {
    for g in both() {
        for h in [(0, 0), (3, -2), (-7, 5)] {
            let (x, y) = g.centre(h);
            assert_eq!(g.hex_at(x + 5.0, y - 5.0), h);
        }
    }
}

#[test]
fn one_hex_gives_one_loop_of_about_its_size() {
    for g in both() {
        let field = clean(g, &set(&[MIDDLE]));
        let paths = field.contours(0.0);
        assert_eq!(paths.len(), 1, "{g:?}");
        assert!(paths[0].closed);
        let share = area(&paths[0]) / hex_area();
        assert!((0.6..1.1).contains(&share), "{share}");
        assert!(field.at(600.0, 375.0) < -12.0);
    }
}

#[test]
fn a_ring_of_hexes_gives_two_loops() {
    for g in both() {
        let field = clean(g, &set(&RING));
        let paths = field.contours(0.0);
        assert_eq!(paths.len(), 2, "{g:?}");
        assert!(field.at(600.0, 375.0) > 0.0, "the lake is open");
    }
}

#[test]
fn a_one_hex_channel_stays_open() {
    for g in both() {
        // all land but one line of hexes, along q, straight or zigzag by orientation
        for channel in [
            hexes_where(g, |x, y| g.hex_at(x, y).1 == 0),
            hexes_where(g, |x, y| g.hex_at(x, y).0 == 0),
        ] {
            let land = hexes_where(g, |x, y| !channel.contains(&g.hex_at(x, y)));
            let field = clean(g, &land);
            for &h in &channel {
                let (x, y) = g.centre(h);
                if (0.0..g.paper.0).contains(&x) && (0.0..g.paper.1).contains(&y) {
                    assert!(field.at(x, y) > 6.0, "{g:?} {h:?} {}", field.at(x, y));
                }
            }
        }
    }
}

#[test]
fn a_one_hex_spit_stays_dry() {
    for g in both() {
        let spit: Vec<_> = (0..6).map(|q| (q, 0)).collect();
        let field = clean(g, &set(&spit));
        assert_eq!(on_paper(g, &field.contours(0.0)).len(), 1);
        // every hex but the tip, which rounds off
        for &h in &spit[1..5] {
            let (x, y) = g.centre(h);
            assert!(field.at(x, y) < -6.0, "{g:?} {h:?} {}", field.at(x, y));
        }
    }
}

/// How far the line at x wanders, for land filling the paper left of a straight painted edge.
fn wander(g: Grid, horizontal: bool) -> f64 {
    let land = hexes_where(g, |x, y| if horizontal { y < 375.0 } else { x < 600.0 });
    let field = clean(g, &land);
    let paths = field.contours(0.0);
    let across: Vec<f64> = on_paper(g, &paths)
        .iter()
        .flat_map(|p| p.points.chunks(2))
        .map(|c| (f64::from(c[0]), f64::from(c[1])))
        .filter(|&(x, y)| {
            if horizontal {
                (200.0..1000.0).contains(&x) && (100.0..650.0).contains(&y)
            } else {
                (150.0..600.0).contains(&y) && (100.0..1100.0).contains(&x)
            }
        })
        .map(|(x, y)| if horizontal { y } else { x })
        .collect();
    let max = across.iter().copied().fold(f64::MIN, f64::max);
    let min = across.iter().copied().fold(f64::MAX, f64::min);
    max - min
}

#[test]
fn a_straight_painted_edge_has_no_hex_steps() {
    for g in both() {
        for horizontal in [true, false] {
            // the hex edges themselves wander 12 to 21 px
            let w = wander(g, horizontal);
            assert!(w < 2.5, "{g:?} horizontal {horizontal}: {w}");
        }
    }
}

#[test]
fn land_painted_to_the_edge_has_no_coast_along_the_frame() {
    for g in both() {
        // only the hexes whose centres are on the paper
        let all = hexes_where(g, |x, y| {
            (0.0..=1200.0).contains(&x) && (0.0..=750.0).contains(&y)
        });
        let field = clean(g, &all);
        assert!(on_paper(g, &field.contours(0.0)).is_empty(), "{g:?}");
        for (x, y) in [(0.0, 0.0), (1200.0, 750.0), (600.0, 0.0), (0.0, 375.0)] {
            assert!(field.at(x, y) < 0.0);
        }
    }
}

#[test]
fn every_path_is_closed_and_an_empty_set_has_none() {
    let g = grid(false);
    assert!(clean(g, &Hexes::new()).contours(0.0).is_empty());
    for p in clean(g, &shore(g).0).contours(0.0) {
        assert!(p.closed);
    }
}

#[test]
fn clean_is_free_of_wobble_and_the_same_seed_gives_the_same_path() {
    let g = grid(false);
    let (land, _) = shore(g);
    let lines = |hand, seed| Field::of(g, &land, hand, seed, LOOSENESS).contours(0.0);
    assert_eq!(lines(Hand::Clean, "a"), lines(Hand::Clean, "b"));
    for hand in [Hand::Drawn, Hand::Scratched] {
        assert_eq!(lines(hand, "a"), lines(hand, "a"));
        assert_ne!(lines(hand, "a"), lines(hand, "b"));
        assert_ne!(lines(hand, "a"), lines(Hand::Clean, "a"));
    }
}

#[test]
fn high_is_never_under_low() {
    for g in both() {
        let (land, flats) = shore(g);
        // the sets the other way round too: scattered hexes, many shared edges
        let speckle = hexes_where(g, |x, y| {
            let h = g.hex_at(x, y);
            (h.0 * 7 + h.1 * 13).rem_euclid(5) < 2
        });
        for (core, fringe) in [(&land, &flats), (&speckle, &land)] {
            for hand in [Hand::Clean, Hand::Scratched] {
                let (high, low) = Field::nested(g, core, fringe, hand, "seed", LOOSENESS);
                let (cols, rows) = high.size();
                for r in 0..rows {
                    for c in 0..cols {
                        assert!(high.sample(c, r) >= low.sample(c, r), "{c} {r}");
                    }
                }
            }
        }
    }
}

#[test]
fn no_fringe_gives_one_line() {
    let g = grid(false);
    let (land, _) = shore(g);
    let (high, low) = Field::nested(g, &land, &Hexes::new(), Hand::Drawn, "seed", LOOSENESS);
    assert_eq!(high, low);
}

#[test]
fn a_hole_in_the_field_leaves_an_open_line() {
    let g = grid(false);
    let field = clean(g, &shore(g).0);
    let holed = field.zip(&field, |v, _| if v.abs() > 30.0 { f32::NAN } else { v });
    assert!(!holed.contours(0.0).is_empty());
    let half = field.zip(&field, |v, _| v);
    assert_eq!(half.contours(0.0), field.contours(0.0));
}

/// Whether a point is inside the closed paths, filled even-odd, and how near their line is.
fn against(paths: &[Path], x: f64, y: f64) -> (bool, f64) {
    let (mut inside, mut near) = (false, f64::MAX);
    for p in paths {
        let n = p.points.len() / 2;
        for i in 0..n {
            let at = |i: usize| {
                let j = 2 * (i % n);
                (f64::from(p.points[j]), f64::from(p.points[j + 1]))
            };
            let (a, b) = (at(i), at(i + 1));
            if (a.1 > y) != (b.1 > y) && x < a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1) {
                inside = !inside;
            }
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            near = near.min((x - a.0 - t * dx).hypot(y - a.1 - t * dy));
        }
    }
    (inside, near)
}

/// A repeatable scatter of hexes, about `percent` in a hundred.
fn random(grid: Grid, seed: u64, percent: u64) -> Hexes {
    hexes_where(grid, |x, y| {
        let (q, r) = grid.hex_at(x, y);
        let mut h = seed ^ (q as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= (r as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
        h = (h ^ (h >> 31)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        (h >> 33) % 100 < percent
    })
}

/// Where a line passes a hex's centre or comes within `0.15` radii of it, as a list.
fn passed_centres(g: Grid, field: &Field, set: &Hexes) -> Vec<String> {
    let lines = field.contours(0.0);
    let on_paper = hexes_where(g, |x, y| {
        (0.0..=g.paper.0).contains(&x) && (0.0..=g.paper.1).contains(&y)
    });
    on_paper
        .into_iter()
        .filter_map(|h| {
            let (x, y) = g.centre(h);
            let (inside, near) = against(&lines, x, y);
            (inside != set.contains(&h) || near <= 0.15 * g.size)
                .then(|| format!("{h:?} inside {inside} {near:.1}"))
        })
        .collect()
}

#[test]
fn no_line_passes_a_hex_centre() {
    // the maps' usual sizes; on the small ones the wobble is as big as a hex's half width
    for size in [10.0, 16.0, 24.0, 48.0] {
        for g in both().map(|g| Grid { size, ..g }) {
            let mut cases = vec![shore(g)];
            for (seed, percent) in [(1, 15), (2, 35), (3, 50), (4, 65), (5, 85)] {
                cases.push((random(g, seed, percent), random(g, seed + 100, 30)));
            }
            // small hexes are many, so fewer scatters of them
            cases.truncate(if size < 24.0 { 3 } else { cases.len() });
            for (case, (core, fringe)) in cases.iter().enumerate() {
                let union: Hexes = core.union(fringe).copied().collect();
                for hand in [Hand::Clean, Hand::Drawn, Hand::Scratched] {
                    for (seed, loose) in [("seed", 0.0), ("seed", 0.5), ("seed:again", 1.0)] {
                        let (high, low) = Field::nested(g, core, fringe, hand, seed, loose);
                        for (field, set) in [(&high, core), (&low, &union)] {
                            let passed = passed_centres(g, field, set);
                            assert!(
                                passed.is_empty(),
                                "{g:?} {case} {hand:?} {loose} {passed:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}

/// Settings along the whole slider.
const SETTINGS: [f64; 5] = [0.0, 0.25, LOOSENESS, 0.75, 1.0];

fn length(paths: &[Path]) -> f64 {
    paths
        .iter()
        .map(|p| {
            let at: Vec<_> = p.points.chunks(2).collect();
            (0..at.len())
                .map(|i| {
                    let (a, b) = (at[i], at[(i + 1) % at.len()]);
                    f64::from(b[0] - a[0]).hypot(f64::from(b[1] - a[1]))
                })
                .sum::<f64>()
        })
        .sum()
}

#[test]
fn the_default_looseness_draws_the_line_as_it_was_before_there_was_one() {
    // the pictures' shore as drawn at 91e485d: paths, their length and their area, both fields
    let before = [
        (false, Hand::Clean, 8, 6148.7, 321_066.0),
        (false, Hand::Drawn, 8, 6152.6, 321_110.0),
        (false, Hand::Scratched, 8, 6224.4, 320_761.0),
        (true, Hand::Clean, 6, 5991.1, 296_821.0),
        (true, Hand::Drawn, 6, 5994.2, 296_060.0),
        (true, Hand::Scratched, 6, 6078.0, 296_066.0),
    ];
    for (flat, hand, count, long, covered) in before {
        let g = grid(flat);
        let (land, flats) = shore(g);
        let (high, low) = Field::nested(g, &land, &flats, hand, "seed", LOOSENESS);
        let paths = [high.contours(0.0), low.contours(0.0)].concat();
        assert_eq!(paths.len(), count, "{flat} {hand:?}");
        assert!((length(&paths) - long).abs() < 1.0, "{}", length(&paths));
        let area: f64 = paths.iter().map(area).sum();
        assert!((area - covered).abs() < 100.0, "{area}");
    }
}

#[test]
fn the_line_gets_shorter_as_it_gets_looser() {
    for g in both() {
        let (land, _) = shore(g);
        let lengths: Vec<f64> = SETTINGS
            .iter()
            .map(|&l| length(&Field::of(g, &land, Hand::Clean, "seed", l).contours(0.0)))
            .collect();
        assert!(lengths.windows(2).all(|w| w[1] < w[0]), "{g:?} {lengths:?}");
    }
}

/// How far the furthest point of `from` that is on the paper is from the line `to`. Off the
/// paper the loops close wherever the raster ends, which nobody sees.
fn furthest(g: Grid, from: &[Path], to: &[Path]) -> f64 {
    from.iter()
        .flat_map(|p| p.points.chunks(2))
        .map(|c| (f64::from(c[0]), f64::from(c[1])))
        .filter(|&(x, y)| (0.0..=g.paper.0).contains(&x) && (0.0..=g.paper.1).contains(&y))
        .map(|(x, y)| against(to, x, y).1)
        .fold(0.0, f64::max)
}

#[test]
fn a_small_step_in_looseness_moves_the_line_a_little() {
    for g in both() {
        for (land, _) in [shore(g), (random(g, 2, 35), Hexes::new())] {
            let lines = |l| Field::of(g, &land, Hand::Drawn, "seed", l).contours(0.0);
            let mut last = lines(0.0);
            for step in 1..=50 {
                let next = lines(f64::from(step) / 50.0);
                let moved = furthest(g, &next, &last).max(furthest(g, &last, &next));
                // a fiftieth of the slider, under a tenth of a hex's radius
                assert!(moved < 0.1 * g.size, "{g:?} step {step}: {moved}");
                last = next;
            }
        }
    }
}

#[test]
fn one_hex_islands_and_channels_survive_at_every_looseness() {
    for g in both() {
        let channel = hexes_where(g, |x, y| g.hex_at(x, y).1 == 0);
        let land = hexes_where(g, |x, y| !channel.contains(&g.hex_at(x, y)));
        for l in SETTINGS {
            let lines = Field::of(g, &set(&[MIDDLE]), Hand::Clean, "seed", l).contours(0.0);
            assert_eq!(lines.len(), 1, "{g:?} {l}");
            let share = area(&lines[0]) / hex_area();
            assert!((0.6..1.1).contains(&share), "{l}: {share}");

            // open all the way along, between the centres too
            let field = Field::of(g, &land, Hand::Clean, "seed", l);
            for &h in &channel {
                let (a, b) = (g.centre(h), g.centre((h.0 + 1, h.1)));
                for t in [0.0, 0.25, 0.5, 0.75] {
                    let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    if (0.0..g.paper.0).contains(&x) && (0.0..g.paper.1).contains(&y) {
                        assert!(field.at(x, y) > 2.0, "{g:?} {l} {h:?} {}", field.at(x, y));
                    }
                }
            }
        }
    }
}

/// The pictures' shore: a mainland with two bays and a headland, a one-hex spit, an islet of
/// three hexes and one of a single hex, a one-hex channel through the west end, and flats uncovered at low water.
fn shore(g: Grid) -> (Hexes, Hexes) {
    // about 12 by 8 hexes, drawn as offset rows: # land, . flats, space sea
    const ROWS: [&str; 10] = [
        "#### #########",
        "#### #########",
        "##### ##  ####",
        "####  #    ###",
        " ...  #..   ##",
        "  .. ##....  #",
        "      #.....  ",
        "        ...   ",
        "  ##          ",
        "  #      #    ",
    ];
    let (mut land, mut flats) = (Hexes::new(), Hexes::new());
    let step = 3f64.sqrt() * g.size;
    // the map's top left corner holds the drawing; its edge hexes run on off the paper
    for (row, line) in ROWS.iter().enumerate() {
        for (col, mark) in line.chars().enumerate() {
            let (x, y) = if g.flat {
                (
                    col as f64 * 1.5 * g.size + 30.0,
                    (row as f64 + 0.5 * (col % 2) as f64) * step + 10.0,
                )
            } else {
                (
                    (col as f64 + 0.5 * (row % 2) as f64) * step + 30.0,
                    row as f64 * 1.5 * g.size + 10.0,
                )
            };
            match mark {
                '#' => land.insert(g.hex_at(x, y)),
                '.' => flats.insert(g.hex_at(x, y)),
                _ => false,
            };
        }
    }
    (land, flats)
}

/// A whole 16:10 map's worth of coast, for timing: a wavy shore, islands and flats.
fn long_shore(g: Grid) -> (Hexes, Hexes) {
    let edge = |x: f64| 330.0 + 120.0 * (x / 95.0).sin() + 60.0 * (x / 37.0).sin();
    let island = |x: f64, y: f64| {
        [
            (200.0, 600.0),
            (520.0, 640.0),
            (900.0, 560.0),
            (1080.0, 680.0),
        ]
        .iter()
        .any(|&(cx, cy)| (x - cx).hypot(y - cy) < 55.0)
    };
    let land = hexes_where(g, |x, y| y < edge(x) || island(x, y));
    let flats = hexes_where(g, |x, y| y >= edge(x) && y < edge(x) + 90.0);
    (land, flats)
}

#[test]
#[ignore = "a measurement: cargo test --release coast_timing -- --ignored --nocapture"]
fn coast_timing() {
    for g in both() {
        let (land, flats) = long_shore(g);
        for hand in [Hand::Clean, Hand::Scratched] {
            for ripples in [false, true] {
                let mut times = Vec::new();
                let mut bytes = 0;
                for _ in 0..50 {
                    let start = Instant::now();
                    let (high, low) = Field::nested(g, &land, &flats, hand, "seed", LOOSENESS);
                    let mut paths = vec![low.contours(0.0), high.contours(0.0)];
                    if ripples {
                        // story 4's load: four ripples and two tide lines
                        for level in [0.35, 0.8, 1.3, 1.9] {
                            paths.push(low.contours(level * g.size));
                        }
                        let t = high.zip(&low, |h, l| {
                            if h >= 0.0 && l < 0.0 && f64::from(h - l) > 0.5 * g.size {
                                h / (h - l)
                            } else {
                                f32::NAN
                            }
                        });
                        paths.push(t.contours(1.0 / 3.0));
                        paths.push(t.contours(2.0 / 3.0));
                    }
                    times.push(start.elapsed().as_secs_f64() * 1000.0);
                    bytes = serde_json::to_string(&paths).unwrap().len();
                }
                times.sort_by(f64::total_cmp);
                println!(
                    "{} {hand:?} {}: p50 {:.1} ms, p90 {:.1} ms, {:.0} KB",
                    if g.flat { "flat" } else { "pointy" },
                    if ripples { "with ripples" } else { "two lines" },
                    times[25],
                    times[44],
                    bytes as f64 / 1000.0
                );
            }
        }
    }
}

fn svg_path(paths: &[Path]) -> String {
    let mut d = String::new();
    for p in paths {
        for (i, c) in p.points.chunks(2).enumerate() {
            let _ = write!(d, "{}{} {}", if i == 0 { "M" } else { "L" }, c[0], c[1]);
        }
        if p.closed {
            d.push('Z');
        }
    }
    d
}

/// The shore as story 2 will fill it, roughly: each region's hexes clipped to its path, with
/// spill hexes lent from the nearest hex of the region.
fn picture(g: Grid, hand: Hand, (land, flats): (Hexes, Hexes)) -> String {
    let (high, low) = Field::nested(g, &land, &flats, hand, "seed", LOOSENESS);
    let (coast, edge) = (low.contours(0.0), high.contours(0.0));
    // the crop round the drawing
    let (w, h) = (640.0, 400.0);
    let mut s = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="#7fa6b0"/>"##,
        w * 3.0,
        h * 3.0
    );
    // the high-water line is inside the low-water one, so flats then land paint all three
    for (lines, colour) in [(&coast, "#9c9a86"), (&edge, "#d6bd80")] {
        let d = svg_path(lines);
        let _ = write!(
            s,
            r##"<path d="{d}" fill="{colour}" fill-rule="evenodd"/>"##
        );
    }
    // the painted hexes, faint, to judge the line against
    for (hexes, opacity) in [(&land, 0.22), (&flats, 0.12)] {
        for &hex in hexes {
            let (x, y) = g.centre(hex);
            let start = if g.flat { 0.0 } else { -30.0f64 };
            let points: String = (0..6)
                .map(|i| {
                    let a = (start + f64::from(i) * 60.0).to_radians();
                    format!("{:.1},{:.1} ", x + g.size * a.cos(), y + g.size * a.sin())
                })
                .collect();
            let _ = write!(
                s,
                r##"<polygon points="{points}" fill="#000" fill-opacity="{}" stroke="#2a2118" stroke-opacity="{opacity}" stroke-width="0.7"/>"##,
                opacity / 4.0
            );
        }
    }
    for hexes in [&land, &flats] {
        for &hex in hexes {
            let (x, y) = g.centre(hex);
            let _ = write!(
                s,
                r##"<circle cx="{x:.1}" cy="{y:.1}" r="1.2" fill="#2a2118" fill-opacity="0.45"/>"##
            );
        }
    }
    let width = match hand {
        Hand::Clean => 2.0,
        Hand::Drawn => 2.2,
        Hand::Scratched => 2.0,
    };
    let mut stroke = |d: String, width: f64, opacity: f64| {
        let _ = write!(
            s,
            r##"<path d="{d}" fill="none" stroke="#2a2118" stroke-width="{width}" stroke-opacity="{opacity}" stroke-linejoin="round" stroke-linecap="round"/>"##
        );
    };
    stroke(svg_path(&coast), width, 1.0);
    stroke(svg_path(&edge), 0.8, 0.7);
    if hand == Hand::Scratched {
        // gone over again, thinner, with a wobble of its own
        let again = Field::nested(g, &land, &flats, hand, "seed:again", LOOSENESS);
        stroke(svg_path(&again.1.contours(0.0)), width * 0.6, 0.9);
    }
    s.push_str("</svg>");
    s
}

#[test]
#[ignore = "writes SVG to look at: FIELD_PICTURES=dir cargo test coast_pictures -- --ignored"]
fn coast_pictures() {
    let dir = std::env::var("FIELD_PICTURES").expect("FIELD_PICTURES names a folder");
    std::fs::create_dir_all(&dir).unwrap();
    for (hand, name) in [
        (Hand::Clean, "clean"),
        (Hand::Drawn, "drawn"),
        (Hand::Scratched, "scratched"),
    ] {
        for g in both() {
            let shape = if g.flat { "-flat-hexes" } else { "" };
            let file = format!("{dir}/coast-line-{name}{shape}.svg");
            std::fs::write(file, picture(g, hand, shore(g))).unwrap();
            // the hard case for the centres: a random scatter
            let scatter = (random(g, 2, 35), random(g, 102, 15));
            let file = format!("{dir}/scatter-{name}{shape}.svg");
            std::fs::write(file, picture(g, hand, scatter)).unwrap();
        }
    }
}
