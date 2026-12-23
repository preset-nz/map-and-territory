//! What the window needs that Rust works out: the object model's projection, mirrored to the
//! webview (rhizome epic 07). A rule written here is not written again in TypeScript: a
//! location's number in its map's key, and the paper size of each map.
//!
//! Rebuilt whole after every change: a campaign is small, and a patch could drift from the
//! tree it came from. Ids are the strings the mirror's rows carry.

use std::collections::BTreeMap;

use rhizome_core::Tree;
use serde::Serialize;

use super::hatch::{self, HatchStyle};
use super::noise::{self, HexNoise};
use super::print::PaperSize;
use super::setting::{self, SettingFacts};
use super::{compass, locations, print};

/// The campaign's derived values, by node id.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Derived {
    /// Each location's number in its map's key. A location in a layer that isn't numbered
    /// has none.
    pub numbers: BTreeMap<String, u32>,
    /// Each map's paper in paper px: its drawn shape on a fixed long side (`print::paper_size`).
    pub papers: BTreeMap<String, PaperSize>,
    /// How each terrain hatches: palette node id, then terrain id (and the five base types).
    pub hatch: BTreeMap<String, BTreeMap<String, HatchStyle>>,
    /// The hexes each Hex Noise layer covers and their values, by layer node id, whatever its
    /// mode (epic 35 story 11): the adapter draws them and a hatch reads them.
    pub noise: BTreeMap<String, HexNoise>,
    /// Each compass's four words, north, east, south, west, by node id (`compass::labels_of`).
    pub compass: BTreeMap<String, [String; 4]>,
    /// Each setting's lock, linked colours and followers, by palette node id (`setting.rs`).
    pub settings: BTreeMap<String, SettingFacts>,
}

impl Derived {
    pub fn of(tree: &Tree) -> Self {
        Self::reusing(tree, Self::default())
    }

    /// [`Derived::of`], taking from `before` the hexes of every noise layer whose inputs are
    /// unchanged: working them out is the one costly part, and most edits don't touch them.
    pub fn reusing(tree: &Tree, mut before: Self) -> Self {
        let mut out = Self {
            hatch: hatch::styles(tree),
            settings: setting::facts(tree),
            ..Self::default()
        };
        for map in tree.nodes().into_iter().filter(|n| n.type_name() == "map") {
            for layer in map
                .order("layers")
                .into_iter()
                .filter(|n| n.type_name() == "hex-noise")
            {
                let inputs = noise::inputs_of(&layer, &map);
                let id = layer.id().to_string();
                let kept = before.noise.remove(&id).filter(|h| h.inputs() == &inputs);
                let mut cells = kept.unwrap_or_else(|| noise::derive(inputs));
                cells.settle(tree, &layer, &map);
                out.noise.insert(id, cells);
            }
            for node in map.order("furniture") {
                if node.type_name() == "compass" {
                    out.compass
                        .insert(node.id().to_string(), compass::labels_of(&node));
                }
            }
            out.papers.insert(
                map.id().to_string(),
                print::paper_size(print::paper_of(&map).as_ref()),
            );
            for placed in locations::places(&map) {
                if let Some(n) = placed.number {
                    out.numbers.insert(placed.place.id().to_string(), n);
                }
            }
        }
        out
    }
}
