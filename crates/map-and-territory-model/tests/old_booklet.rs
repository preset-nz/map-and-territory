//! A booklet saved before pages had a layout of their own (epic 32 story 4b): a copy of
//! `booklet.campaign` as it was, never written again. Its pages print as they did, each with
//! its map's layout.

use std::collections::BTreeSet;
use std::path::Path;

use map_and_territory_model::print::{booklet_pages, sheet, Icons};
use map_and_territory_model::{Derived, MapAndTerritory};
use rhizome_pom::{Document, FileStore};
use serde_json::json;

#[test]
fn a_page_with_no_layout_of_its_own_prints_with_its_maps() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/booklet-without-page-layouts.campaign");
    let (mut d, _): (Document<MapAndTerritory>, _) = Document::open(FileStore, path).unwrap();
    assert!(d
        .tree()
        .at("/pages")
        .unwrap()
        .order("pages")
        .iter()
        .all(|p| !p.is_set("layout")));

    let maps: Vec<(String, String)> = d
        .tree()
        .at("/maps")
        .unwrap()
        .order("maps")
        .iter()
        .map(|m| (m.path().to_string(), m.id().to_string()))
        .collect();
    let printed = Derived::of(d.tree()).placed;
    assert_eq!(printed.len(), maps.len(), "every map is on a page");
    // several layouts, so a page reading its own default would show
    assert!(printed.values().collect::<BTreeSet<_>>().len() > 3);
    let sheets = |d: &Document<MapAndTerritory>| -> Vec<_> {
        maps.iter()
            .flat_map(|(at, _)| [1, 2].map(|n| sheet(d, at, n).unwrap()))
            .collect()
    };
    let in_booklet = sheets(&d);
    for (at, id) in &maps {
        let own = d.tree().at(at.as_str()).unwrap().value("layout");
        assert_eq!(
            own,
            Some(rhizome_core::Value::Choice(printed[id].clone())),
            "{at}"
        );
    }
    // the booklet's pages print the same map on the same page
    for (n, page) in booklet_pages(&d, &Icons::new()).iter().enumerate() {
        if let Some(map) = &page.map {
            assert_eq!(page.sheet.map, sheet(&d, map, n + 1).unwrap().map, "{map}");
        }
    }
    // choosing the schema's default on such a page stores it, though the page reads as that
    let (at, _) = maps
        .iter()
        .find(|(_, id)| printed[id] != "map-top")
        .unwrap();
    let page = d
        .tree()
        .at(at.as_str())
        .unwrap()
        .referrers()
        .into_iter()
        .find(|(n, _)| n.type_name() == "page")
        .map(|(n, _)| n.path().to_string())
        .unwrap();
    d.run(
        "value.set",
        &json!({ "at": page, "key": "layout", "value": "map-top" }),
    )
    .unwrap();
    assert_eq!(d.tree().undo_label(), Some("Set Layout"));
    let id = d.tree().at(at.as_str()).unwrap().id().to_string();
    assert_eq!(Derived::of(d.tree()).placed[&id], "map-top");
    d.undo().unwrap();
    // as a collection every map prints with its own layout
    d.run("booklet.set", &json!({ "booklet": "none" })).unwrap();
    assert!(Derived::of(d.tree()).placed.is_empty());
    assert_eq!(sheets(&d), in_booklet);
}
