//! What the window needs that Rust works out: the object model's projection, mirrored to the
//! webview (rhizome epic 07). A rule written here is not written again in TypeScript: a
//! location's number in its map's key, and the paper size of each map.
//!
//! Rebuilt whole after every change: a campaign is small, and a patch could drift from the
//! tree it came from. Ids are the strings the mirror's rows carry.

use std::collections::BTreeMap;

use rhizome_core::{Tree, Value};
use serde::Serialize;

use super::coast::{self, Coast};
use super::coords::{self, HexNames};
use super::field::joined;
use super::hatch::{self, HatchStyle};
use super::noise::{self, HexNoise};
use super::print::PaperSize;
use super::setting::{self, SettingFacts};
use super::{booklet, compass, locations, print, terrain, views};
use rhizome_core::Node;

/// The campaign's derived values, by node id.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Derived {
    /// Each location's number in its map's key. A location in a layer that isn't numbered
    /// has none.
    pub numbers: BTreeMap<String, u32>,
    /// Each map's paper in paper px: its drawn shape on a fixed long side (`print::paper_size`).
    pub papers: BTreeMap<String, PaperSize>,
    /// Each map's grid ink as a CSS hex colour, by map node id (`print::grid_ink`).
    pub inks: BTreeMap<String, String>,
    /// How each terrain hatches: palette node id, then terrain id (and the five base types).
    pub hatch: BTreeMap<String, BTreeMap<String, HatchStyle>>,
    /// The hexes each Hex Noise layer covers and their values, by layer node id, whatever its
    /// mode (epic 35 story 11): the adapter draws them and a hatch reads them.
    pub noise: BTreeMap<String, HexNoise>,
    /// Each compass's four words, north, east, south, west, by node id (`compass::labels_of`).
    pub compass: BTreeMap<String, [String; 4]>,
    /// What each coast layer that is drawn draws, by layer id (epic 36, `coast.rs`): the
    /// topmost visible coast of each source. A source named here draws no fill of its own.
    pub coast: BTreeMap<String, Coast>,
    /// The same for each view, by map node id then layer id: a view can draw another edge over
    /// a source than its base does, and the same one in another shape.
    #[serde(rename = "viewCoast", skip_serializing_if = "BTreeMap::is_empty")]
    pub view_coast: BTreeMap<String, BTreeMap<String, Coast>>,
    /// What a painted hex naming a terrain its setting lacks draws as: palette node id (`""`
    /// with none), then `terrainId|baseType`, to a terrain id (`terrain.rs`).
    pub stands: BTreeMap<String, BTreeMap<String, String>>,
    /// Each setting's lock, linked colours and followers, by palette node id (`setting.rs`).
    pub settings: BTreeMap<String, SettingFacts>,
    /// The maps on a booklet's pages, by map node id, each with the layout it prints with
    /// there (`booklet::layout_of`). A map that isn't here is on no page.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub placed: BTreeMap<String, String>,
    /// Each map's named hexes, by map node id, whether or not the grid prints them
    /// (`coords.rs`, epic 38).
    pub coordinates: BTreeMap<String, HexNames>,
    /// The layers each view draws, bottom first, by map node id (`views::stack`). A plain
    /// map draws its `layers` order and has no entry.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub stacks: BTreeMap<String, Vec<String>>,
    /// `stacks` with the layers the view itself hides, each in its place: its layer list.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub listed: BTreeMap<String, Vec<String>>,
}

impl Derived {
    pub fn of(tree: &Tree) -> Self {
        Self::reusing(tree, Self::default())
    }

    /// [`Derived::of`], taking from `before` the hexes of every noise layer, the lines of
    /// every coast and the names of every map whose inputs are unchanged: working them out is
    /// the costly part, and most edits don't touch them.
    pub fn reusing(tree: &Tree, mut before: Self) -> Self {
        let mut out = Self {
            hatch: hatch::styles(tree),
            stands: terrain::stands(tree),
            settings: setting::facts(tree),
            ..Self::default()
        };
        let mut jobs: Vec<Job> = Vec::new();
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
            let view = views::is_view(&map).then(|| map.id().to_string());
            let mut before_here = view
                .as_ref()
                .and_then(|v| before.view_coast.remove(v))
                .unwrap_or_default();
            if let Some(v) = &view {
                out.view_coast.entry(v.clone()).or_default();
            }
            for (layer, source) in coast::drawn(&map) {
                let inputs = coast::inputs_of(tree, &layer, &source, &map);
                let id = layer.id().to_string();
                let kept = match view {
                    Some(_) => before_here.remove(&id),
                    None => before.coast.remove(&id),
                };
                match kept.filter(|c| c.inputs() == &inputs) {
                    Some(shape) => out.put(view.clone(), id, shape),
                    // a base's coast a view draws unchanged is worked out once
                    None => match jobs.iter_mut().find(|j| j.id == id && j.inputs == inputs) {
                        Some(job) => job.maps.push(view.clone()),
                        None => jobs.push(Job {
                            maps: vec![view.clone()],
                            id,
                            source: source.id().to_string(),
                            inputs,
                        }),
                    },
                }
            }
            for node in map.order("furniture") {
                if node.type_name() == "compass" {
                    out.compass
                        .insert(node.id().to_string(), compass::labels_of(&node));
                }
            }
            if booklet::page_of(tree, &map).is_some() {
                if let Some(Value::Choice(layout)) = booklet::layout_of(tree, &map) {
                    out.placed.insert(map.id().to_string(), layout);
                }
            }
            let grid = coords::Grid::of(&map);
            let id = map.id().to_string();
            let kept = before.coordinates.remove(&id).filter(|n| n.grid == grid);
            out.coordinates
                .insert(id, kept.unwrap_or_else(|| coords::names(grid)));
            out.inks
                .insert(map.id().to_string(), css(print::grid_ink(tree, &map)));
            out.papers.insert(
                map.id().to_string(),
                print::paper_size(print::paper_of(&map).as_ref()),
            );
            for placed in locations::places(&map) {
                if let Some(n) = placed.number {
                    out.numbers.insert(placed.place.id().to_string(), n);
                }
            }
            if views::is_view(&map) {
                let listed = views::listed(&map);
                let id = |(n, _): &(Node<'_>, bool)| n.id().to_string();
                let id_of = map.id().to_string();
                out.stacks.insert(
                    id_of.clone(),
                    listed.iter().filter(|(_, drawn)| *drawn).map(id).collect(),
                );
                out.listed.insert(id_of, listed.iter().map(id).collect());
            }
        }
        // side by side: painting a base changes its coast and each view's at once
        let shapes: Vec<Coast> = std::thread::scope(|s| {
            let threads: Vec<_> = jobs
                .iter()
                .map(|j| s.spawn(|| coast::derive(j.source.clone(), j.inputs.clone())))
                .collect();
            threads.into_iter().map(joined).collect()
        });
        for (job, shape) in jobs.into_iter().zip(shapes) {
            for view in job.maps {
                out.put(view, job.id.clone(), shape.clone());
            }
        }
        out
    }

    fn put(&mut self, view: Option<String>, layer: String, shape: Coast) {
        match view {
            Some(v) => self.view_coast.entry(v).or_default().insert(layer, shape),
            None => self.coast.insert(layer, shape),
        };
    }
}

/// A coast still to be worked out, and the maps that draw it (`None`: a map that is no view).
struct Job {
    maps: Vec<Option<String>>,
    id: String,
    source: String,
    inputs: coast::Inputs,
}

/// A colour as the webview writes one: `#rrggbb`, with alpha after when it isn't opaque.
fn css(c: [f64; 4]) -> String {
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let [r, g, b, a] = c.map(byte);
    if c[3] >= 1.0 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
    }
}
