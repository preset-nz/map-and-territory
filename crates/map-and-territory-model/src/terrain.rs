//! Which terrain of a setting a painted hex is (epic 26). The one place this is decided: the
//! coast reads it here, and the webview reads the projection's [`stands`] for its fills, hatch
//! marks and fill tool.

use std::collections::BTreeMap;

use rhizome_core::{Node, Tree, Value};

use super::freeform::CHUNKS;
use super::kinds::BASE_TYPES;
use super::marks::Symbol;
use super::palette::{palette_of, terrains_of};
use super::views;

/// A setting's terrains as `(id, base type, symbol)`, in its order. With no setting at all they
/// are the five base types.
pub(crate) struct Terrains(Vec<(String, String, Option<String>)>);

impl Terrains {
    /// The terrains of the setting `map` draws with.
    pub(crate) fn of(tree: &Tree, map: &Node<'_>) -> Self {
        let Some(palette) = palette_of(tree, map) else {
            return Self(
                BASE_TYPES
                    .iter()
                    .map(|b| ((*b).to_string(), (*b).to_string(), None))
                    .collect(),
            );
        };
        Self(
            terrains_of(&palette)
                .into_iter()
                .enumerate()
                // one the window can't draw is one it doesn't have (`terrainsOf`, `frame.ts`)
                .filter(|(_, t)| BASE_TYPES.contains(&t.base_type.as_str()))
                .map(|(i, t)| {
                    let id = if t.id.is_empty() { i.to_string() } else { t.id };
                    (id, t.base_type, t.symbol)
                })
                .collect(),
        )
    }

    pub(crate) fn has(&self, id: &str) -> bool {
        self.0.iter().any(|t| t.0 == id)
    }

    pub(crate) fn base_of(&self, id: &str) -> Option<&str> {
        self.0.iter().find(|t| t.0 == id).map(|t| t.1.as_str())
    }

    /// What a terrain edge draws on a hex of this terrain; `base` is the hex's own base type,
    /// for one the setting lacks.
    pub(crate) fn symbol_of(&self, id: &str, base: &str) -> Symbol {
        let own = self.0.iter().find(|t| t.0 == id);
        Symbol::of(
            own.and_then(|t| t.2.as_deref()),
            own.map_or(base, |t| t.1.as_str()),
        )
    }

    /// The terrains in order, as `(id, base type)`.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|t| (t.0.as_str(), t.1.as_str()))
    }

    pub(crate) fn first_of(&self, base: &str) -> Option<&str> {
        self.0.iter().find(|t| t.1 == base).map(|t| t.0.as_str())
    }

    /// The terrain a hex draws as, in this order: its id; else the first of its base type;
    /// else, for an old hex whose id is itself a base type, the first of that type; else the
    /// first plains. None when the setting has no plains either.
    pub(crate) fn resolve(&self, id: &str, base: &str) -> Option<&str> {
        self.iter()
            .find(|t| t.0 == id)
            .map(|t| t.0)
            .or_else(|| self.first_of(base))
            .or_else(|| self.first_of(id))
            .or_else(|| self.first_of("plains"))
    }
}

/// How a `(terrain id, base type)` pair is named in [`stands`].
fn pair(id: &str, base: &str) -> String {
    format!("{id}|{base}")
}

/// For every painted pair whose id its map's setting lacks, the terrain it draws as, by palette
/// node id (`""` with none). A pair whose id the setting has needs no entry: it is that terrain.
/// Reads each chunk's list of distinct voxels, never its cells.
pub(crate) fn stands(tree: &Tree) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut out: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for map in tree.nodes().into_iter().filter(|n| n.type_name() == "map") {
        let terrains = Terrains::of(tree, &map);
        let key = palette_of(tree, &map).map_or_else(String::new, |p| p.id().to_string());
        let table = out.entry(key).or_default();
        let mut add = |id: &str, base: &str| {
            if !terrains.has(id) {
                if let Some(to) = terrains.resolve(id, base) {
                    table.insert(pair(id, base), to.to_string());
                }
            }
        };
        // a hex that names nothing
        add("", "");
        for layer in views::stack(&map) {
            // a Hex Noise layer paints one terrain
            if let Some(Value::Text(id) | Value::Choice(id)) = layer.value("terrain") {
                add(&id, "");
            }
            for chunk in layer.order(CHUNKS) {
                let Some(Value::Shaped(v)) = chunk.value_ref("voxels") else {
                    continue;
                };
                for voxel in v["palette"].as_array().into_iter().flatten() {
                    add(
                        voxel["terrainId"].as_str().unwrap_or_default(),
                        voxel["baseType"].as_str().unwrap_or_default(),
                    );
                }
            }
        }
    }
    out
}
