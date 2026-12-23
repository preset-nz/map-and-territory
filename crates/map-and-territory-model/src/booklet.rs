//! Booklets (epic 32 story 3). A campaign is a loose collection of maps until its `booklet`
//! value names a booklet type; then it prints as the pages under `/pages`, in the stored
//! order `pages`: the cover first, the back last, at least two pages between. A page refers
//! to at most one map, and a map sits on at most one page. The `maps` order is untouched.
//!
//! The campaign's check holds the page count however the tree is edited (epic 33 story 1): in
//! a booklet, at least the cover, two pages and the back, in whole steps of the type. So a
//! plain `value.set` of `booklet` or `doubleSided`, or deleting a page, is refused when it
//! would break that; the commands below keep it.
//!
//! Commands: `booklet.set` changes the booklet type or Double-sided (on, a campaign with no
//! pages yet gets a cover, a page per map and a back, and the pages pad to the type);
//! `pages.add` adds the type's step of blank pages before the back; `page.set-map` puts a map
//! on a page, or takes it off.
//!
//! A page has its own `layout` (story 4b), copied from its map when the map is placed or the
//! booklet is turned on, and it is the one that prints while the map is on the page
//! ([`layout_of`]). The map's own `layout` is never written by any of this. A page that
//! stores none, as in files from before it had one, prints with its map's.

use rhizome_core::{Edit, Node, NodeId, Ref, Tree, Value};
use rhizome_pom::{payload, Commands, Document, Error, Outcome};
use serde::Deserialize;

use super::commands::next_name;
use super::kinds::MAPS;
use super::{MapAndTerritory, CAMPAIGN};

type Doc = Document<MapAndTerritory>;

/// The category and stored order that hold a booklet's pages.
pub const PAGES: &str = "pages";
/// The reference key from a page to its map.
pub const MAP: &str = "map";
/// The value a map and a page keep their page layout under.
pub const LAYOUT: &str = "layout";
/// The campaign's booklet types: none (a collection of maps), a spine booklet, stapled pages.
pub const BOOKLETS: &[&str] = &["none", "spine", "stapled"];
/// Cover, two pages, back.
const MIN_PAGES: usize = 4;

/// How many pages Add Page adds: a spine booklet folds sheets of four; stapled pages go one
/// at a time, or two when printed on both sides (Georg, 2026-10-28).
pub fn step(booklet: &str, double_sided: bool) -> usize {
    match booklet {
        "spine" => 4,
        "stapled" if double_sided => 2,
        _ => 1,
    }
}

/// The page count `n` pads to: at least the cover, two pages and the back, then up to the
/// next whole step.
pub fn padded(n: usize, step: usize) -> usize {
    n.max(MIN_PAGES).div_ceil(step) * step
}

/// A page lives in `/pages`, and the map it shows is on no other page.
pub fn check_page(n: &Node<'_>) -> Result<(), String> {
    match n.parent() {
        Some(p) if p.is_category() && p.name() == PAGES => {}
        _ => return Err("a page goes under /pages".into()),
    }
    let Some(map) = n.resolve(MAP) else {
        return Ok(());
    };
    if map.type_name() != "map" {
        return Err("a page shows a map".into());
    }
    let pages = map
        .referrers()
        .into_iter()
        .filter(|(r, key)| *key == MAP && r.type_name() == "page")
        .count();
    if pages > 1 {
        return Err("a map goes on one page only".into());
    }
    Ok(())
}

/// A campaign's booklet type ("none" when unset) and whether it prints on both sides.
fn settings(campaign: &Node<'_>) -> (String, bool) {
    let kind = match campaign.value("booklet") {
        Some(Value::Choice(k) | Value::Text(k)) if !k.is_empty() => k,
        _ => "none".to_string(),
    };
    let double = !matches!(campaign.value("doubleSided"), Some(Value::Bool(false)));
    (kind, double)
}

/// Whether the campaign is a booklet.
pub fn is_on(tree: &Tree) -> bool {
    tree.at(CAMPAIGN).is_some_and(|c| settings(&c).0 != "none")
}

/// The pages, cover first.
pub fn pages(tree: &Tree) -> Vec<Node<'_>> {
    tree.at("/pages")
        .map(|p| p.order(PAGES))
        .unwrap_or_default()
}

/// The page `map` is on: in a booklet, the page that shows it. A collection keeps its pages,
/// but no map is on one.
pub fn page_of<'a>(tree: &'a Tree, map: &Node<'a>) -> Option<Node<'a>> {
    if settings(&tree.at(CAMPAIGN)?).0 == "none" {
        return None;
    }
    map.referrers()
        .into_iter()
        .find(|(r, key)| *key == MAP && r.type_name() == "page")
        .map(|(r, _)| r)
}

/// The layout `map` prints with: its page's while it is on one, else its own.
pub fn layout_of(tree: &Tree, map: &Node<'_>) -> Option<Value> {
    page_of(tree, map)
        .filter(|page| page.is_set(LAYOUT))
        .and_then(|page| page.value(LAYOUT))
        .or_else(|| map.value(LAYOUT))
}

/// Gives the page its map's layout.
fn copy_layout(tx: &mut Edit<'_>, page: NodeId, map: NodeId) -> rhizome_core::Result<()> {
    match tx.at(map).and_then(|m| m.value(LAYOUT)) {
        Some(layout) => tx.set_value(page, LAYOUT, layout),
        None => Ok(()),
    }
}

/// The campaign's booklet type and its step.
fn booklet_of(d: &Doc) -> (String, usize) {
    let Some(c) = d.tree().at(CAMPAIGN) else {
        return ("none".into(), 1);
    };
    let (kind, double) = settings(&c);
    let step = step(&kind, double);
    (kind, step)
}

/// In a booklet, `/pages` holds at least the cover, two pages and the back, in whole steps
/// of the type. A collection's pages are kept as they are, for turning the booklet on again.
pub fn check_campaign(n: &Node<'_>) -> Result<(), String> {
    let (kind, double) = settings(n);
    if kind == "none" {
        return Ok(());
    }
    let count = n
        .parent()
        .and_then(|c| c.parent())
        .and_then(|root| root.child(PAGES))
        .map_or(0, |p| p.order(PAGES).len());
    let step = step(&kind, double);
    if count < MIN_PAGES {
        return Err(format!(
            "a booklet has a cover, two pages and a back at the least, not {count} pages"
        ));
    }
    if !count.is_multiple_of(step) {
        return Err(format!(
            "this booklet's pages go in {step}s, so it can't have {count}"
        ));
    }
    Ok(())
}

fn page_ids(tx: &Edit<'_>, pages: NodeId) -> Vec<NodeId> {
    tx.at(pages)
        .map(|p| p.order(PAGES).iter().map(|n| n.id()).collect())
        .unwrap_or_default()
}

/// A page named `name` (or the next "Page NN"), showing `map` when given, not yet in the order.
fn new_page(
    tx: &mut Edit<'_>,
    pages: NodeId,
    name: Option<&str>,
    map: Option<NodeId>,
) -> rhizome_core::Result<NodeId> {
    let name = name.map_or_else(|| next_name(tx, pages, "Page"), str::to_string);
    let page = tx.add_unique(pages, "page", "page")?;
    tx.set_value(page, "name", Value::Text(name))?;
    if let Some(map) = map {
        tx.set_ref(page, MAP, Ref::here(map))?;
        copy_layout(tx, page, map)?;
    }
    Ok(page)
}

/// Blank pages before the back until the booklet has `to` pages.
fn pad(tx: &mut Edit<'_>, pages: NodeId, to: usize) -> rhizome_core::Result<()> {
    let mut order = page_ids(tx, pages);
    while order.len() < to {
        let page = new_page(tx, pages, None, None)?;
        // before the back, which stays last
        let at = order.len().saturating_sub(1);
        order.insert(at, page);
    }
    tx.set_order(pages, PAGES, order)
}

/// A cover, a page for each map in `maps` order, and a back.
fn build(tx: &mut Edit<'_>, pages: NodeId) -> rhizome_core::Result<()> {
    let maps: Vec<NodeId> = tx
        .at(format!("/{MAPS}").as_str())
        .map(|m| m.order(MAPS).iter().map(|n| n.id()).collect())
        .unwrap_or_default();
    let mut order = vec![new_page(tx, pages, Some("Cover"), None)?];
    for map in maps {
        order.push(new_page(tx, pages, None, Some(map))?);
    }
    order.push(new_page(tx, pages, Some("Back"), None)?);
    tx.set_order(pages, PAGES, order)
}

#[derive(Deserialize)]
struct MapArgs {
    at: String,
    /// The map's path; none takes the page's map off.
    map: Option<String>,
}

/// The page at `at` and the map `map` names, checked: a page, a map, on no other page.
fn page_and_map(d: &Doc, a: &MapArgs) -> Result<(NodeId, Option<NodeId>), Error> {
    let page = match d.tree().at(a.at.as_str()) {
        Some(n) if n.type_name() == "page" => n,
        _ => return Err(Error::Payload(format!("{} isn't a page", a.at))),
    };
    let Some(path) = &a.map else {
        return Ok((page.id(), None));
    };
    let map = match d.tree().at(path.as_str()) {
        Some(n) if n.type_name() == "map" => n,
        _ => return Err(Error::Payload(format!("{path} isn't a map"))),
    };
    let elsewhere = map
        .referrers()
        .into_iter()
        .any(|(r, key)| key == MAP && r.type_name() == "page" && r.id() != page.id());
    if elsewhere {
        return Err(Error::Payload("that map is on another page".into()));
    }
    Ok((page.id(), Some(map.id())))
}

/// Either or both of the campaign's booklet values; the other keeps its value.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetArgs {
    booklet: Option<String>,
    double_sided: Option<bool>,
}

/// The booklet type and Double-sided `a` asks for, or why not; `None` when nothing changes.
fn wanted(d: &Doc, a: &SetArgs) -> Result<Option<(String, bool)>, Error> {
    let now = d
        .tree()
        .at(CAMPAIGN)
        .map_or(("none".to_string(), true), |c| settings(&c));
    let kind = a.booklet.clone().unwrap_or_else(|| now.0.clone());
    if !BOOKLETS.contains(&kind.as_str()) {
        return Err(Error::Payload(format!("no booklet type {kind}")));
    }
    let double = a.double_sided.unwrap_or(now.1);
    Ok(((kind.clone(), double) != now).then_some((kind, double)))
}

fn pages_id(d: &Doc) -> Result<NodeId, Error> {
    d.tree()
        .at(format!("/{PAGES}").as_str())
        .map(|n| n.id())
        .ok_or_else(|| Error::Payload("the campaign has no /pages".into()))
}

pub fn declare(c: &mut Commands<MapAndTerritory>) {
    c.add(
        "booklet.set",
        |_| "Make Booklet".into(),
        |d: &Doc, p: &serde_json::Value| {
            payload::<SetArgs>(p).is_ok_and(|a| matches!(wanted(d, &a), Ok(Some(_))))
        },
        |d: &mut Doc, p: &serde_json::Value| {
            let a: SetArgs = payload(p)?;
            let Some((kind, double)) = wanted(d, &a)? else {
                return Err(Error::Payload("the booklet is that already".into()));
            };
            let pages = pages_id(d)?;
            let turned_on = booklet_of(d).0 == "none" && kind != "none";
            let label = match (&a.booklet, kind.as_str()) {
                (Some(_), "none") => "Make Collection",
                (Some(_), _) => "Make Booklet",
                (None, _) => "Set Double-sided",
            };
            Ok(Outcome::from(
                d.edit(label, |tx| {
                    tx.set_value(CAMPAIGN, "booklet", Value::Choice(kind.clone()))?;
                    tx.set_value(CAMPAIGN, "doubleSided", Value::Bool(double))?;
                    if kind == "none" {
                        // the pages stay, for turning it back on
                        return Ok(());
                    }
                    if page_ids(tx, pages).is_empty() {
                        build(tx, pages)?;
                    }
                    if turned_on {
                        // the pages kept from before take their maps' layouts as they are now
                        for page in page_ids(tx, pages) {
                            let map = tx.at(page).and_then(|p| p.resolve(MAP)).map(|m| m.id());
                            if let Some(map) = map {
                                copy_layout(tx, page, map)?;
                            }
                        }
                    }
                    let n = page_ids(tx, pages).len();
                    pad(tx, pages, padded(n, step(&kind, double)))
                })?
                .1,
            ))
        },
    );
    c.add(
        "pages.add",
        |d: &Doc| {
            if booklet_of(d).1 == 1 {
                "Add Page".into()
            } else {
                "Add Pages".into()
            }
        },
        |d: &Doc, _: &serde_json::Value| booklet_of(d).0 != "none",
        |d: &mut Doc, _: &serde_json::Value| {
            let (kind, step) = booklet_of(d);
            if kind == "none" {
                return Err(Error::Payload("the campaign isn't a booklet".into()));
            }
            let pages = pages_id(d)?;
            let label = if step == 1 { "Add Page" } else { "Add Pages" };
            Ok(Outcome::from(
                d.edit(label, |tx| {
                    // a campaign saved before the campaign's check (epic 33) may name a booklet
                    // and have no pages; this repairs it
                    if page_ids(tx, pages).is_empty() {
                        build(tx, pages)?;
                    }
                    let n = page_ids(tx, pages).len();
                    pad(tx, pages, padded(n + step, step))
                })?
                .1,
            ))
        },
    );
    c.add(
        "page.set-map",
        |_| "Set Page Map".into(),
        |d: &Doc, p: &serde_json::Value| {
            payload::<MapArgs>(p).is_ok_and(|a| page_and_map(d, &a).is_ok())
        },
        |d: &mut Doc, p: &serde_json::Value| {
            let a: MapArgs = payload(p)?;
            let (page, map) = page_and_map(d, &a)?;
            let label = if map.is_some() {
                "Put Map on Page"
            } else {
                "Take Map off Page"
            };
            Ok(Outcome::from(
                d.edit(label, |tx| match map {
                    Some(m) => {
                        // the map already there keeps the page's layout
                        let there = tx.at(page).and_then(|p| p.resolve(MAP)).map(|n| n.id());
                        if there != Some(m) {
                            copy_layout(tx, page, m)?;
                        }
                        tx.set_ref(page, MAP, Ref::here(m))
                    }
                    None => tx.clear_ref(page, MAP),
                })?
                .1,
            ))
        },
    );
}
