//! Map views (epic 37): a map with a `base` draws that map's layers and its own, and has no
//! paper or hex grid of its own. [`stack`] is the layers a map draws; `map.order(LAYERS)` is
//! only the layers it owns.

use std::collections::BTreeSet;

use rhizome_core::{Node, Value};

use super::kinds::LAYERS;

/// A map's reference to the map it is a view of.
pub const BASE: &str = "base";
/// The base layers a view doesn't draw, by node id: a node holds no list of references.
pub const HIDDEN: &str = "hidden";
/// On a view's own layer, the base layer it sits on.
pub const ABOVE: &str = "above";

pub(crate) fn is_view(map: &Node<'_>) -> bool {
    map.reference(BASE).is_some()
}

/// The map, then its base, and so on down; stops rather than go round a cycle.
pub(crate) fn chain<'a>(map: &Node<'a>) -> Vec<Node<'a>> {
    let mut out = vec![*map];
    while let Some(base) = out[out.len() - 1]
        .resolve(BASE)
        .filter(|b| b.type_name() == "map" && out.iter().all(|m| m.id() != b.id()))
    {
        out.push(base);
    }
    out
}

/// The `paper` or `hexgrid` a map draws with: its own, or the one at the bottom of its bases.
pub(crate) fn anchor<'a>(map: &Node<'a>, kind: &str) -> Option<Node<'a>> {
    chain(map)
        .pop()?
        .order(LAYERS)
        .into_iter()
        .find(|n| n.type_name() == kind)
}

pub(crate) fn hidden(map: &Node<'_>) -> BTreeSet<String> {
    match map.value(HIDDEN) {
        Some(Value::Shaped(j)) => serde_json::from_value(j).unwrap_or_default(),
        _ => BTreeSet::new(),
    }
}

/// The layers `map` draws, bottom first.
pub fn stack<'a>(map: &Node<'a>) -> Vec<Node<'a>> {
    listed(map)
        .into_iter()
        .filter_map(|(n, drawn)| drawn.then_some(n))
        .collect()
}

/// The layers `map` lists, bottom first, and whether it draws each: one it hides is listed,
/// one a map below it hides is not. A view's own layer sits just above its `above` layer,
/// hidden or not, and just below the hexgrid when that is gone.
pub(crate) fn listed<'a>(map: &Node<'a>) -> Vec<(Node<'a>, bool)> {
    let mut maps = chain(map);
    let Some(bottom) = maps.pop() else {
        return Vec::new();
    };
    // every layer of the chain: drawn, hidden by the view in hand, or (None) by one below it
    let mut all: Vec<(Node<'a>, Option<bool>)> = bottom
        .order(LAYERS)
        .into_iter()
        .map(|n| (n, Some(true)))
        .collect();
    for view in maps.into_iter().rev() {
        let hidden = hidden(&view);
        for (n, drawn) in &mut all {
            if *drawn == Some(false) {
                *drawn = None;
            } else if !matches!(n.type_name(), "paper" | "hexgrid")
                && hidden.contains(&n.id().to_string())
            {
                *drawn = drawn.map(|_| false);
            }
        }
        let own: Vec<_> = view
            .order(LAYERS)
            .into_iter()
            .map(|n| {
                let on = n.resolve(ABOVE).map(|a| a.id()).filter(|a| {
                    all.iter()
                        .any(|(b, _)| b.id() == *a && b.type_name() != "hexgrid")
                });
                (n, on)
            })
            .collect();
        let loose = || own.iter().filter(|(_, on)| on.is_none());
        let mut next = Vec::with_capacity(all.len() + own.len());
        let mut below_grid = false;
        for (n, drawn) in all {
            if n.type_name() == "hexgrid" {
                next.extend(loose().map(|(l, _)| (*l, Some(true))));
                below_grid = true;
            }
            next.push((n, drawn));
            next.extend(
                own.iter()
                    .filter(|(_, on)| *on == Some(n.id()))
                    .map(|(l, _)| (*l, Some(true))),
            );
        }
        if !below_grid {
            next.extend(loose().map(|(l, _)| (*l, Some(true))));
        }
        all = next;
    }
    all.into_iter()
        .filter_map(|(n, drawn)| Some((n, drawn?)))
        .collect()
}

/// The part of the `map` check that is a view's: its base is a map in the campaign, and the
/// bases end.
pub(crate) fn check(map: &Node<'_>) -> Result<(), String> {
    let chain = chain(map);
    let last = chain[chain.len() - 1];
    if !is_view(&last) {
        return Ok(());
    }
    match last.resolve(BASE) {
        None => Err("a view's base map isn't in the campaign".into()),
        Some(b) if b.type_name() != "map" => Err("a view's base is a map".into()),
        Some(_) => Err("a map can't be a view of itself".into()),
    }
}
