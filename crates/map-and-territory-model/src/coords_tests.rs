//! Hex names (epic 38): the counting, both schemes and both orientations, and what `Derived`
//! carries of them.

use std::collections::BTreeSet;

use rhizome_core::IdSource;
use rhizome_pom::{Document, MemoryStore};
use serde_json::json;

use super::coords::{name, names, parse, Grid, Label, Scheme};
use super::derived::Derived;
use super::MapAndTerritory;

/// The default map's paper with a grid of radius 24.
fn grid(flat: bool) -> Grid {
    Grid {
        paper: (1200.0, 750.0),
        inset: 0.0,
        size: 24.0,
        flat,
        scheme: Scheme::Chess,
        start_column: 1,
        start_row: 1,
        from_bottom: false,
        every: 1,
    }
}

/// The hex called `text`, checked to be called that.
fn hex(text: &str, grid: &Grid) -> (i32, i32) {
    let (q, r) = parse(text, grid).unwrap_or_else(|| panic!("no hex {text}"));
    assert_eq!(name(q, r, grid).as_deref(), Some(text));
    (q, r)
}

/// A hex's centre in paper px.
fn centre((q, r): (i32, i32), g: &Grid) -> (f64, f64) {
    let (q, r, s) = (f64::from(q), f64::from(r), 3f64.sqrt());
    let (x, y) = if g.flat {
        (1.5 * q, s * (r + q / 2.0))
    } else {
        (s * (q + r / 2.0), 1.5 * r)
    };
    (x * g.size + g.paper.0 / 2.0, y * g.size + g.paper.1 / 2.0)
}

#[test]
fn every_named_hex_parses_back_in_both_orientations_and_schemes() {
    for flat in [false, true] {
        for scheme in [Scheme::Chess, Scheme::Numeric] {
            for from_bottom in [false, true] {
                let g = Grid {
                    scheme,
                    from_bottom,
                    ..grid(flat)
                };
                let all = names(g.clone());
                assert!(all.name.len() > 300, "{}", all.name.len());
                assert_eq!(
                    all.name.iter().collect::<BTreeSet<_>>().len(),
                    all.name.len()
                );
                for i in 0..all.name.len() {
                    let at = (all.q[i], all.r[i]);
                    assert_eq!(name(at.0, at.1, &g).as_ref(), Some(&all.name[i]));
                    assert_eq!(parse(&all.name[i], &g), Some(at), "{}", all.name[i]);
                }
            }
        }
    }
}

#[test]
fn a_named_hex_has_its_centre_and_its_anchor_on_the_paper() {
    for flat in [false, true] {
        for size in [8.0, 16.0, 24.0, 25.0, 37.3, 120.0] {
            let g = Grid { size, ..grid(flat) };
            let named: BTreeSet<(i32, i32)> = {
                let all = names(g.clone());
                all.q.into_iter().zip(all.r).collect()
            };
            for q in -130..130 {
                for r in -100..100 {
                    let (x, y) = centre((q, r), &g);
                    let on = x >= -1e-6
                        && x <= g.paper.0 + 1e-6
                        && y - 0.62 * size >= -1e-6
                        && y <= g.paper.1 + 1e-6;
                    assert_eq!(named.contains(&(q, r)), on, "{flat} {size} {q},{r}");
                    assert_eq!(name(q, r, &g).is_some(), on, "{flat} {size} {q},{r}");
                }
            }
        }
    }
}

/// Pointy-top: columns are zigzags, and the leftmost one is that of the unshifted rows.
#[test]
fn the_first_column_and_row_of_a_pointy_grid() {
    let g = grid(false);
    // the top row's first hex: the topmost centre whose anchor is still on the paper
    let (x, y) = centre(hex("A1", &g), &g);
    assert!(
        x < 3f64.sqrt() * 24.0 && (14.88..14.88 + 36.0).contains(&y),
        "{x} {y}"
    );
    // the next row is half a hex across, in the same column letter
    let (x2, y2) = centre(hex("A2", &g), &g);
    assert!(((x2 - x).abs() - 3f64.sqrt() * 12.0).abs() < 1e-9);
    assert!((y2 - y - 36.0).abs() < 1e-9);
    // left of A there is nothing
    let (q, r) = hex("A1", &g);
    assert_eq!(name(q - 1, r, &g), None);
    assert_eq!(name(q, r - 1, &g), None);
}

/// A half hex cut by the paper's edge is named only when its centre and anchor are on it.
#[test]
fn half_hex_columns_and_rows() {
    let width = 3f64.sqrt() * 10.0;
    // pointy, radius 10: columns `width` apart, centred. Five and a bit widths across
    // leaves the unshifted rows a hex with its centre just on the paper at each side
    let g = Grid {
        paper: (width * 4.0, 100.0),
        size: 10.0,
        ..grid(false)
    };
    // rows are 15 apart about the middle (50): 5 to 95. The row at 5 would have its anchor
    // at -1.2, so row 1 is the one at 20, unshifted, with a half hex at each side
    let (x, y) = centre(hex("A1", &g), &g);
    assert!(x.abs() < 1e-9 && (y - 20.0).abs() < 1e-9, "{x} {y}");
    let (x, y) = centre(hex("A2", &g), &g);
    assert!(
        (x - width / 2.0).abs() < 1e-9,
        "a shifted row starts half a hex in: {x}"
    );
    assert!((y - 35.0).abs() < 1e-9, "{y}");
    // five hexes across the unshifted row, four across the shifted one
    assert!(parse("E1", &g).is_some() && parse("E2", &g).is_none());
    assert!(parse("A6", &g).is_some() && parse("A7", &g).is_none());

    // flat: odd columns sit half a row down
    let row = 3f64.sqrt() * 10.0;
    let g = Grid {
        paper: (60.0, row * 4.0),
        size: 10.0,
        ..grid(true)
    };
    // columns at 0, 15, 30, 45, 60. Row 1 is the topmost named one in any column: B's and
    // D's, half a row down. The even columns' hex on the paper's top edge has its anchor off
    // it, so they start at row 2
    let (x, y) = centre(hex("B1", &g), &g);
    assert!(
        (x - 15.0).abs() < 1e-9 && (y - row / 2.0).abs() < 1e-9,
        "{x} {y}"
    );
    let (x, y) = centre(hex("A2", &g), &g);
    assert!(x.abs() < 1e-9 && (y - row).abs() < 1e-9, "{x} {y}");
    assert_eq!(parse("A1", &g), None);
}

#[test]
fn c4_is_0304() {
    for flat in [false, true] {
        let chess = grid(flat);
        let numeric = Grid {
            scheme: Scheme::Numeric,
            ..chess.clone()
        };
        assert_eq!(hex("C4", &chess), hex("0304", &numeric));
    }
}

#[test]
fn aa_follows_z_and_past_99_takes_three_digits() {
    let g = Grid {
        start_column: 26,
        ..grid(false)
    };
    let (q, r) = hex("Z1", &g);
    assert_eq!(name(q + 1, r, &g).as_deref(), Some("AA1"));
    let g = Grid {
        start_column: 702,
        ..grid(false)
    };
    let (q, r) = hex("ZZ1", &g);
    assert_eq!(name(q + 1, r, &g).as_deref(), Some("AAA1"));

    let g = Grid {
        scheme: Scheme::Numeric,
        start_column: 99,
        ..grid(false)
    };
    let (q, r) = hex("9901", &g);
    assert_eq!(name(q + 1, r, &g).as_deref(), Some("100001"));
    let g = Grid {
        scheme: Scheme::Numeric,
        start_row: 100,
        ..grid(false)
    };
    hex("001100", &g);
}

#[test]
fn rows_count_up_from_the_start_row() {
    for flat in [false, true] {
        let g = Grid {
            start_row: 11,
            from_bottom: true,
            ..grid(flat)
        };
        let all = names(g.clone());
        let at = |i: usize| centre((all.q[i], all.r[i]), &g).1;
        let lowest = (0..all.name.len()).map(at).fold(0.0, f64::max);
        let row = |n: &str| -> u32 { n.trim_start_matches(char::is_alphabetic).parse().unwrap() };
        // the lowest hexes are on row 11; no row is below it
        for (i, n) in all.name.iter().enumerate() {
            assert!(row(n) >= 11);
            if (at(i) - lowest).abs() < 1e-6 {
                assert_eq!(row(n), 11, "{n}");
            }
        }
        // further up a column is higher on the page and numbered higher
        let (x, y12) = centre(hex("A12", &g), &g);
        let (x13, y13) = centre(hex("A13", &g), &g);
        assert!(y13 < y12);
        // a pointy column zigzags, a flat one is straight
        assert_eq!((x - x13).abs() < 1e-6, flat);
    }
}

#[test]
fn parse_refuses_what_name_would_not_write() {
    let chess = grid(false);
    let numeric = Grid {
        scheme: Scheme::Numeric,
        ..chess.clone()
    };
    assert_eq!(parse("c4", &chess), parse("C4", &chess));
    assert!(parse("C4", &chess).is_some());
    for text in [
        "", "C", "4", "C04", "C0", " C4", "C4 ", "0304", "ZZ1", "C999", "4C",
    ] {
        assert_eq!(parse(text, &chess), None, "{text:?}");
    }
    for text in ["C4", "304", "34", "003004", "00304", "0004", "9999"] {
        assert_eq!(parse(text, &numeric), None, "{text:?}");
    }
}

#[test]
fn a_paper_too_small_for_a_hex_names_none() {
    for flat in [false, true] {
        let g = Grid {
            paper: (30.0, 20.0),
            size: 120.0,
            ..grid(flat)
        };
        assert!(names(g.clone()).name.is_empty());
        assert_eq!(name(0, 0, &g), None);
        assert_eq!(parse("A1", &g), None);
    }
}

#[test]
fn derived_names_every_map_and_keeps_them_while_the_grid_holds() {
    let mut d: Document<MapAndTerritory> =
        Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap();
    d.run("node.add", &json!({ "parent": "/maps", "type": "map" }))
        .unwrap();
    let id = d.tree().at("/maps/map").unwrap().id().to_string();
    let set = |d: &mut Document<MapAndTerritory>, key: &str, value: serde_json::Value| {
        d.run(
            "value.set",
            &json!({ "at": "/maps/map/hexgrid", "key": key, "value": value }),
        )
        .unwrap();
    };
    // `coordinates` is `none`, and the names are there all the same
    let before = d.projection().coordinates[&id].clone();
    assert!(before.name.iter().any(|n| n == "C4"));
    let held = d.projection().coordinates[&id].q.as_ptr();
    set(&mut d, "lineWidth", json!(3.0));
    set(&mut d, "coordinates", json!("cells"));
    assert_eq!(d.projection().coordinates[&id].q.as_ptr(), held);
    assert_eq!(d.projection().coordinates[&id], before);

    set(&mut d, "coordinateScheme", json!("numeric"));
    set(&mut d, "startColumn", json!(3));
    set(&mut d, "startRow", json!(11));
    set(&mut d, "rowsFrom", json!("bottom"));
    let after = &d.projection().coordinates[&id];
    assert_ne!(after.key, before.key);
    assert!(after.name.iter().any(|n| n == "0311"));
    assert!(!after.name.iter().any(|n| n == "0210"));
    assert_eq!(*after, Derived::of(d.tree()).coordinates[&id]);
}

/// Long and Page are made to be trimmed: nothing is named in the 1/72 round them.
#[test]
fn a_trimmed_shape_names_only_the_hexes_inside_the_trim() {
    // 1200 paper px on the long side, so 3 mm of 216 is 1200/72
    let inset = 1200.0 / 72.0;
    let short = |w: f64, h: f64| 1200.0 * h / w;
    let papers = [
        ("18:5", "landscape", (1200.0, short(18.0, 5.0))),
        ("18:5", "portrait", (short(18.0, 5.0), 1200.0)),
        ("77:108", "landscape", (1200.0, short(108.0, 77.0))),
        ("77:108", "portrait", (short(108.0, 77.0), 1200.0)),
    ];
    let mut d: Document<MapAndTerritory> =
        Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap();
    d.run("node.add", &json!({ "parent": "/maps", "type": "map" }))
        .unwrap();
    let id = d.tree().at("/maps/map").unwrap().id().to_string();
    let set = |d: &mut Document<MapAndTerritory>, at: &str, key: &str, value: serde_json::Value| {
        d.run(
            "value.set",
            &json!({ "at": at, "key": key, "value": value }),
        )
        .unwrap();
    };
    for (aspect, orientation, paper) in papers {
        set(&mut d, "/maps/map/paper", "aspect", json!(aspect));
        set(&mut d, "/maps/map/paper", "orientation", json!(orientation));
        for flat in [false, true] {
            for size in [8.0, 16.0, 24.0, 37.3, 120.0] {
                let how = if flat { "flat" } else { "pointy" };
                set(&mut d, "/maps/map/hexgrid", "orientation", json!(how));
                set(&mut d, "/maps/map/hexgrid", "size", json!(size));
                let all = d.projection().coordinates[&id].clone();
                let g = Grid {
                    paper,
                    inset,
                    size,
                    ..grid(flat)
                };
                assert!((all.inset - inset).abs() < 1e-9);
                let named: BTreeSet<(i32, i32)> =
                    all.q.iter().copied().zip(all.r.clone()).collect();
                for q in -200..200 {
                    for r in -200..200 {
                        let (x, y) = centre((q, r), &g);
                        let low = inset - 1e-6;
                        let inside = x >= low
                            && x <= paper.0 - low
                            && y - 0.62 * size >= low
                            && y <= paper.1 - low;
                        assert_eq!(
                            named.contains(&(q, r)),
                            inside,
                            "{aspect} {orientation} {flat} {size} {q},{r}"
                        );
                        assert_eq!(name(q, r, &g).is_some(), inside);
                    }
                }
                for i in 0..all.name.len() {
                    let at = (all.q[i], all.r[i]);
                    assert_eq!(name(at.0, at.1, &g).as_ref(), Some(&all.name[i]));
                    assert_eq!(parse(&all.name[i], &g), Some(at), "{}", all.name[i]);
                }
                // counted from the first name inside the trim
                if !all.name.is_empty() {
                    assert!(all.name.iter().any(|n| n.starts_with('A')));
                    assert!(all
                        .name
                        .iter()
                        .any(|n| n.trim_start_matches(char::is_alphabetic) == "1"));
                }
            }
        }
    }
    // any other shape has no trim
    set(&mut d, "/maps/map/paper", "aspect", json!("16:9"));
    assert_eq!(d.projection().coordinates[&id].inset, 0.0);
}

/// The border's labels as text.
fn texts(labels: &[Label]) -> Vec<&str> {
    labels.iter().map(|l| l.text.as_str()).collect()
}

/// Every named hex's name starts with a column the border labels and ends with a row it does,
/// and the labels stand in the middle of those columns and rows.
#[test]
fn the_border_labels_the_columns_and_rows_the_names_use() {
    for flat in [false, true] {
        for scheme in [Scheme::Chess, Scheme::Numeric] {
            for from_bottom in [false, true] {
                let g = Grid {
                    scheme,
                    from_bottom,
                    start_column: 3,
                    start_row: 11,
                    ..grid(flat)
                };
                let all = names(g.clone());
                let (columns, rows) = (&all.border.columns, &all.border.rows);
                for i in 0..all.name.len() {
                    let (x, y) = centre((all.q[i], all.r[i]), &g);
                    let name = all.name[i].as_str();
                    let column = columns
                        .iter()
                        .find(|c| match scheme {
                            Scheme::Chess => {
                                name.trim_end_matches(|d: char| d.is_ascii_digit()) == c.text
                            }
                            Scheme::Numeric => name.starts_with(&c.text),
                        })
                        .unwrap_or_else(|| panic!("no column for {name}"));
                    let row = rows
                        .iter()
                        .find(|r| match scheme {
                            Scheme::Chess => name.trim_start_matches(char::is_alphabetic) == r.text,
                            Scheme::Numeric => name.ends_with(&r.text),
                        })
                        .unwrap_or_else(|| panic!("no row for {name}"));
                    // straight ones exactly, zigzags within half a hex
                    let half = 3f64.sqrt() * 12.0 + 1e-9;
                    let (across, down) = if g.flat { (1e-9, half) } else { (half, 1e-9) };
                    assert!((column.near - x).abs() <= across, "{name} {}", column.near);
                    assert!((column.far - x).abs() <= across, "{name} {}", column.far);
                    assert!((row.near - y).abs() <= down, "{name} {}", row.near);
                    assert!((row.far - y).abs() <= down, "{name} {}", row.far);
                }
            }
        }
    }
}

/// A zigzag's label stands by the first hex inside the neatline, from its own side.
#[test]
fn a_zigzags_label_stands_by_the_hex_next_to_it() {
    // columns 36 px apart from the middle (600): the first inside the neatline (24) is 15
    // columns left of it, an odd one; the last is 15 to the right
    let g = grid(true);
    let all = names(g.clone());
    let by = |text: &str| centre(hex(text, &g), &g).1;
    let (first, last) = (600.0 - 36.0 * 15.0, 600.0 + 36.0 * 15.0);
    let near = all
        .name
        .iter()
        .enumerate()
        .filter(|(i, _)| (centre((all.q[*i], all.r[*i]), &g).0 - first).abs() < 1e-6)
        .map(|(_, n)| n.as_str())
        .collect::<Vec<_>>();
    for label in &all.border.rows {
        if let Some(name) = near
            .iter()
            .find(|n| n.trim_start_matches(char::is_alphabetic) == label.text)
        {
            assert!((label.near - by(name)).abs() < 1e-9, "{name}");
        }
    }
    assert!(all
        .border
        .columns
        .iter()
        .any(|c| (c.near - last).abs() < 1e-9));
    // both ends odd: rows stand at the same height on both sides
    assert!(all
        .border
        .rows
        .iter()
        .all(|r| (r.near - r.far).abs() < 1e-9));
}

#[test]
fn the_border_labels_every_nth_from_the_first() {
    for flat in [false, true] {
        let one = names(grid(flat));
        let three = names(Grid {
            every: 3,
            ..grid(flat)
        });
        assert_eq!(three.name, one.name, "the hexes all keep their names");
        assert_ne!(three.key, one.key);
        assert_eq!(&texts(&three.border.columns)[..3], ["A", "D", "G"]);
        assert_eq!(&texts(&three.border.rows)[..3], ["1", "4", "7"]);
        assert_eq!(
            three.border.columns.len(),
            one.border.columns.len().div_ceil(3)
        );
        // counted up the page from the bottom row, too
        let up = names(Grid {
            every: 5,
            from_bottom: true,
            start_row: 11,
            scheme: Scheme::Numeric,
            ..grid(flat)
        });
        assert_eq!(up.border.rows.last().unwrap().text, "11");
        assert_eq!(up.border.columns[0].text, "01");
        assert_eq!(up.border.columns[1].text, "06");
    }
}

#[test]
fn the_border_starts_at_the_trim() {
    let plain = names(grid(true));
    assert_eq!((plain.border.neat, plain.border.size), (24.0, 12.0));
    let inset = 1200.0 / 72.0;
    let trimmed = names(Grid {
        inset,
        ..grid(true)
    });
    assert!((trimmed.border.neat - inset - 24.0).abs() < 1e-9);
}

#[test]
fn coordinates_moves_no_name_and_every_is_read_from_the_grid() {
    let mut d: Document<MapAndTerritory> =
        Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap();
    d.run("node.add", &json!({ "parent": "/maps", "type": "map" }))
        .unwrap();
    let id = d.tree().at("/maps/map").unwrap().id().to_string();
    let set = |d: &mut Document<MapAndTerritory>, key: &str, value: serde_json::Value| {
        d.run(
            "value.set",
            &json!({ "at": "/maps/map/hexgrid", "key": key, "value": value }),
        )
        .unwrap();
    };
    let before = d.projection().coordinates[&id].clone();
    for choice in ["cells", "edges", "both", "none"] {
        set(&mut d, "coordinates", json!(choice));
        assert_eq!(d.projection().coordinates[&id], before, "{choice}");
    }
    set(&mut d, "coordinateEvery", json!(2));
    let after = &d.projection().coordinates[&id];
    assert_ne!(after.key, before.key);
    assert_eq!(after.name, before.name);
    assert_eq!(after.border.columns[1].text, "C");
}
