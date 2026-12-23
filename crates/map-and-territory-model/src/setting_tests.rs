//! The lock, Make It Ours and the edits to a setting, through commands by id.

use rhizome_core::{IdSource, Value};
use rhizome_pom::{Document, MemoryStore};
use serde_json::{json, Value as Json};

use super::palette::{catalogue, rgba, terrains_of, PaletteAggregate, PaletteState, Roles};
use super::setting::{built_in, facts, state_of, LOCKED};
use super::MapAndTerritory;
use rhizome_pom::Aggregate;

type Doc = Document<MapAndTerritory>;

const CAMPAIGN: &str = "/campaign/campaign";
const BUILT_IN: &str = "/themes/doom-forge";
const OURS: &str = "/themes/our-forge";

fn new_doc() -> Doc {
    Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap()
}

fn run(d: &mut Doc, id: &str, p: Json) -> Result<(), String> {
    d.run(id, &p).map(|_| ()).map_err(|e| e.to_string())
}

fn make_ours(d: &mut Doc, at: &str, name: &str) -> Result<(), String> {
    run(d, "setting.make-ours", json!({ "at": at, "name": name }))
}

fn add_map(d: &mut Doc) -> String {
    run(d, "node.add", json!({ "parent": "/maps", "type": "map" })).unwrap();
    let maps = d.tree().at("/maps").unwrap().order("maps");
    maps.last().unwrap().path().to_string()
}

fn state(d: &Doc, at: &str) -> PaletteState {
    PaletteAggregate.get(d.tree().at(at).unwrap())
}

fn follows(d: &Doc, at: &str) -> Option<String> {
    let theme = d.tree().at(at).unwrap().resolve("palette");
    theme.map(|n| n.path().to_string())
}

fn doom_forge() -> PaletteState {
    catalogue()
        .into_iter()
        .find(|(n, _)| *n == "Doom Forge")
        .unwrap()
        .1
}

/// The slots Rust links with `slot` in the setting at `at`.
fn linked(d: &Doc, at: &str, slot: &str) -> Vec<String> {
    let id = d.tree().at(at).unwrap().id().to_string();
    facts(d.tree())[&id].uses[slot].clone()
}

fn colour(d: &mut Doc, at: &str, slots: &[String], hex: &str) -> Result<(), String> {
    let p = json!({ "at": at, "slots": slots, "colour": rgba(hex) });
    run(d, "setting.set-colour", p)
}

/// Our copy, with two terrains and the grid line made one colour.
fn ours_with_a_shared_ink() -> Doc {
    let mut d = new_doc();
    make_ours(&mut d, CAMPAIGN, "Our Forge").unwrap();
    let s = state(&d, OURS);
    let slots: Vec<String> = [
        format!("terrain:{}", s.terrains[0].id),
        format!("terrain:{}", s.terrains[1].id),
        "role:gridLine".to_string(),
    ]
    .into();
    colour(&mut d, OURS, &slots, "#10262e").unwrap();
    d
}

#[test]
fn a_copy_leaves_the_built_in_as_it_was_and_takes_one_undo_step() {
    let mut d = new_doc();
    make_ours(&mut d, CAMPAIGN, "  Our Forge ").unwrap();
    assert_eq!(state(&d, BUILT_IN), doom_forge());
    let ours = state(&d, OURS);
    assert_eq!(ours.name, "Our Forge");
    assert_eq!(
        PaletteState {
            name: "Doom Forge".into(),
            ..ours
        },
        doom_forge()
    );
    assert_eq!(follows(&d, CAMPAIGN).as_deref(), Some(OURS));
    assert_eq!(built_in(&d.tree().at(OURS).unwrap()), None);
    assert_eq!(d.tree().undo_label(), Some("Make It Ours"));

    d.undo().unwrap();
    assert!(d.tree().at(OURS).is_none());
    assert_eq!(follows(&d, CAMPAIGN).as_deref(), Some(BUILT_IN));
}

#[test]
fn the_copy_goes_to_whoever_the_setting_came_from() {
    let mut d = new_doc();
    let map = add_map(&mut d);
    // the map follows the campaign, so the campaign gets the copy
    make_ours(&mut d, &map, "Ours").unwrap();
    assert_eq!(follows(&d, CAMPAIGN).as_deref(), Some("/themes/ours"));
    assert_eq!(d.tree().at(&*map).unwrap().reference("palette"), None);

    run(
        &mut d,
        "palette.use",
        json!({ "at": map, "preset": "Space Opera" }),
    )
    .unwrap();
    make_ours(&mut d, &map, "Far Stars").unwrap();
    assert_eq!(follows(&d, &map).as_deref(), Some("/themes/far-stars"));
    assert_eq!(follows(&d, CAMPAIGN).as_deref(), Some("/themes/ours"));
}

#[test]
fn a_name_is_needed_and_must_be_new() {
    let mut d = new_doc();
    for name in ["", "   ", "Doom Forge", "space opera"] {
        assert!(make_ours(&mut d, CAMPAIGN, name).is_err(), "{name:?}");
    }
    assert_eq!(follows(&d, CAMPAIGN).as_deref(), Some(BUILT_IN));
    make_ours(&mut d, CAMPAIGN, "Ours").unwrap();
    assert!(
        make_ours(&mut d, CAMPAIGN, "Again").is_err(),
        "already ours"
    );

    let map = add_map(&mut d);
    let args = json!({ "at": map, "preset": "Data Nexus" });
    run(&mut d, "palette.use", args).unwrap();
    let taken = make_ours(&mut d, &map, "OURS").unwrap_err();
    assert!(taken.contains("already a setting"), "{taken}");
}

#[test]
fn a_built_ins_copy_refuses_every_value_edit() {
    let mut d = new_doc();
    let red = json!([1.0, 0.0, 0.0, 1.0]);
    let id = state(&d, BUILT_IN).terrains[0].id.clone();
    let edits = [
        (
            "value.set",
            json!({ "at": BUILT_IN, "key": "gridLine", "value": red }),
        ),
        (
            "values.set",
            json!({ "changes": [{ "at": BUILT_IN, "key": "name", "value": "Mine" }] }),
        ),
        ("node.rename", json!({ "at": BUILT_IN, "name": "Mine" })),
        (
            "setting.set-colour",
            json!({ "at": BUILT_IN, "slots": ["role:accent"], "colour": red }),
        ),
        (
            "setting.set-terrain",
            json!({ "at": BUILT_IN, "id": id, "key": "name", "value": "Mine" }),
        ),
    ];
    for (command, args) in edits {
        let said = run(&mut d, command, args).unwrap_err();
        assert!(said.contains(LOCKED), "{command}: {said}");
    }
    assert_eq!(state(&d, BUILT_IN), doom_forge());
}

#[test]
fn a_linked_colour_change_is_one_undo_step() {
    let mut d = ours_with_a_shared_ink();
    let before = state(&d, OURS);
    let first = format!("terrain:{}", before.terrains[0].id);
    let together = linked(&d, OURS, &first);
    assert!(together.len() >= 3, "{together:?}");

    colour(&mut d, OURS, &together, "#e6c35c").unwrap();
    let after = state(&d, OURS);
    let sand = rgba("#e6c35c");
    assert_eq!(after.terrains[0].colour, sand);
    assert_eq!(after.terrains[1].colour, sand);
    assert_eq!(after.grid_line, sand);
    assert_eq!(d.tree().undo_label(), Some("Set Colour"));

    d.undo().unwrap();
    assert_eq!(state(&d, OURS), before);
}

#[test]
fn just_this_one_changes_one() {
    let mut d = ours_with_a_shared_ink();
    let before = state(&d, OURS);
    colour(&mut d, OURS, &["role:gridLine".into()], "#e6c35c").unwrap();
    let after = state(&d, OURS);
    assert_eq!(after.grid_line, rgba("#e6c35c"));
    assert_eq!(after.terrains, before.terrains);
}

#[test]
fn a_terrains_words_and_type_are_set_one_at_a_time() {
    let mut d = new_doc();
    make_ours(&mut d, CAMPAIGN, "Our Forge").unwrap();
    let id = state(&d, OURS).terrains[0].id.clone();
    let mut set = |key: &str, value: &str| {
        let p = json!({ "at": OURS, "id": id, "key": key, "value": value });
        run(&mut d, "setting.set-terrain", p)
    };
    set("name", "Black Mires").unwrap();
    set("baseType", "forest").unwrap();
    set("description", "Deep.").unwrap();
    assert!(set("baseType", "lava").is_err());
    assert!(set("colour", "#000000").is_err());
    let t = terrains_of(&d.tree().at(OURS).unwrap()).remove(0);
    assert_eq!(
        (t.name.as_str(), t.base_type.as_str()),
        ("Black Mires", "forest")
    );
    assert_eq!(t.description.as_deref(), Some("Deep."));
    assert_eq!(d.tree().undo_label(), Some("Set Description"));
}

#[test]
fn the_facts_name_the_maps_that_follow() {
    let mut d = new_doc();
    let first = add_map(&mut d);
    let second = add_map(&mut d);
    let args = json!({ "at": second, "preset": "Data Nexus" });
    run(&mut d, "palette.use", args).unwrap();
    let id = d.tree().at(BUILT_IN).unwrap().id().to_string();
    let f = facts(d.tree()).remove(&id).unwrap();
    assert!(f.locked);
    let name = d.tree().at(&*first).unwrap().value("name");
    assert_eq!(name, Some(Value::Text(f.maps[0].clone())));
    assert_eq!(f.maps.len(), 1);
}

#[test]
fn our_setting_survives_save_and_reopen() {
    let store = MemoryStore::default();
    let mut d = Document::new_with_ids(store.clone(), IdSource::sequential()).unwrap();
    make_ours(&mut d, CAMPAIGN, "Our Forge").unwrap();
    colour(&mut d, OURS, &["role:gridLine".into()], "#10262e").unwrap();
    let before = state(&d, OURS);
    d.save_as("/ours.campaign").unwrap();

    let (d, _report) = Doc::open(store, "/ours.campaign").unwrap();
    assert_eq!(state(&d, OURS), before);
    assert_eq!(follows(&d, CAMPAIGN).as_deref(), Some(OURS));
    assert_eq!(built_in(&d.tree().at(OURS).unwrap()), None);
    assert_eq!(state(&d, BUILT_IN), doom_forge());
}

fn luminance(c: [f64; 4]) -> f64 {
    let lin = |x: f64| {
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

#[test]
fn every_built_in_has_its_roles_and_its_marked_terrains_read() {
    for (name, s) in catalogue() {
        let (Some(_), Some(on_dark), Some(water)) = (s.ink, s.ink_on_dark, s.water) else {
            panic!("{name} lacks a role");
        };
        assert!(s.terrains.iter().all(|t| t.colour != water), "{name}");
        assert!(s.terrains.iter().any(|t| t.ink_on_dark), "{name}");
        for t in s.terrains.iter().filter(|t| t.ink_on_dark) {
            let ratio = (luminance(on_dark) + 0.05) / (luminance(t.colour) + 0.05);
            assert!(ratio >= 3.0, "{name}, {}: {ratio:.2}", t.name);
        }
    }
}

/// A new document saved, its role values and marks taken out of the text, and opened again:
/// what a file from before the roles is.
fn without_roles(mut d: Doc, store: &MemoryStore) -> Doc {
    fn strip(v: &mut Json) {
        match v {
            Json::Object(o) => {
                for key in ["ink", "inkOnDark", "water"] {
                    o.remove(key);
                }
                o.values_mut().for_each(strip);
            }
            Json::Array(a) => a.iter_mut().for_each(strip),
            _ => {}
        }
    }
    d.save_as("/old.campaign").unwrap();
    let mut file: Json = serde_json::from_str(&store.get("/old.campaign").unwrap()).unwrap();
    strip(&mut file);
    store.put("/old.campaign", &file.to_string());
    Document::open(store.clone(), "/old.campaign").unwrap().0
}

#[test]
fn an_old_built_in_copy_stays_locked_and_takes_the_built_ins_roles() {
    let store = MemoryStore::default();
    let d = Document::new_with_ids(store.clone(), IdSource::sequential()).unwrap();
    let mut d = without_roles(d, &store);
    let theme = d.tree().at(BUILT_IN).unwrap();
    assert!(!theme.is_set("ink"));
    assert_eq!(built_in(&theme), Some("Doom Forge"));
    assert_eq!(state_of(&theme), doom_forge());
    make_ours(&mut d, CAMPAIGN, "Our Forge").unwrap();
    let ours = d.tree().at(OURS).unwrap();
    assert!(["ink", "inkOnDark", "water"].iter().all(|k| ours.is_set(k)));
    assert_eq!(state(&d, OURS).terrains, doom_forge().terrains);
}

#[test]
fn an_old_edited_setting_looks_as_it_did() {
    let store = MemoryStore::default();
    let mut d = Document::new_with_ids(store.clone(), IdSource::sequential()).unwrap();
    make_ours(&mut d, CAMPAIGN, "Our Forge").unwrap();
    let d = without_roles(d, &store);
    let theme = d.tree().at(OURS).unwrap();
    assert_eq!(built_in(&theme), None);
    let roles = Roles::of(&state_of(&theme));
    let was = doom_forge();
    assert_eq!(roles.ink, was.grid_line);
    assert_eq!(roles.ink_on_dark, was.background);
    assert_eq!(roles.water, was.terrains[0].colour);
    assert!(terrains_of(&theme).iter().all(|t| !t.ink_on_dark));
}

#[test]
fn marking_a_terrain_is_one_undo_step_and_the_lock_refuses_it() {
    let mark =
        |at: &str| json!({ "at": at, "id": "bone-fields", "key": "inkOnDark", "value": "true" });
    let mut d = new_doc();
    let refused = run(&mut d, "setting.set-terrain", mark(BUILT_IN)).unwrap_err();
    assert!(refused.contains(LOCKED), "{refused}");
    make_ours(&mut d, CAMPAIGN, "Our Forge").unwrap();
    let before = state(&d, OURS);
    run(&mut d, "setting.set-terrain", mark(OURS)).unwrap();
    assert!(state(&d, OURS).terrains[1].ink_on_dark);
    assert_eq!(d.tree().undo_label(), Some("Set Ink"));
    d.undo().unwrap();
    assert_eq!(state(&d, OURS), before);
}

#[test]
fn a_terrain_takes_a_symbol_and_gives_it_back_to_its_type() {
    let mut d = new_doc();
    make_ours(&mut d, CAMPAIGN, "Our Forge").unwrap();
    let set = |to: &str| json!({ "at": OURS, "id": "bone-fields", "key": "symbol", "value": to });
    let symbol = |d: &Doc| state(d, OURS).terrains[1].symbol.clone();
    assert_eq!(symbol(&d), None);
    run(&mut d, "setting.set-terrain", set("stones")).unwrap();
    assert_eq!(symbol(&d).as_deref(), Some("stones"));
    assert_eq!(d.tree().undo_label(), Some("Set Symbol"));
    run(&mut d, "setting.set-terrain", set("turrets")).unwrap_err();
    run(&mut d, "setting.set-terrain", set("auto")).unwrap();
    assert_eq!(symbol(&d), None);
}
