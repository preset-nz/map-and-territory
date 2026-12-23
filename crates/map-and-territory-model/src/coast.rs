//! The coast layer (epic 36): a layer that reads a freeform layer of its map, or of a base of
//! it (epic 37), and draws the
//! smooth line between its land and its sea, with the fills stopped at that line. This file is
//! the kind's rule: the `source` check, `coast.add` and `coast.link`, and what a coast draws,
//! worked out from `field.rs` and put in the projection. It draws nothing; the adapter does.
//!
//! The terrain edge (epic 41) is the same derivation read another way: floor inside a heavy
//! wall, on a pale band over whatever is painted outside. It shares the source, the regions,
//! the field and the line.
//!
//! Three regions, painted in this order so no paper shows where they meet: the sea's hexes
//! whole, the flats' clipped to the low-water line, the land's clipped to the high-water line.
//! Each region has its own hexes and *spill* hexes, lent the terrain of the nearest own hex, so
//! the clip is full right up to the line.

use std::collections::{BTreeMap, BTreeSet};

use rhizome_core::{Node, NodeId, Ref, Tree, Value};
use rhizome_pom::{payload, Commands, Document, Error, Outcome};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

use super::cliffs::{hachures, rock};
use super::commands::add_layer;
use super::field::{joined, Classes, Field, Grid, Hand, Hexes, Path, LOOSENESS, NEIGHBOURS, STEP};
use super::freeform::{CHUNK, CHUNKS};
use super::hatch::{fnv1a64, AddArgs};
use super::kinds::{COAST, TERRAIN_EDGE};
use super::marks::{self, Symbol};
use super::noise::Perlin;
use super::terrain::Terrains;
use super::views;
use super::{coords, print, voxels, MapAndTerritory};

type Doc = Document<MapAndTerritory>;

/// The reference key to the freeform layer the coast reads.
pub const SOURCE: &str = "source";
/// The terrain ids that are dry at high water.
pub const INSIDE: &str = "inside";
/// The terrain ids uncovered at low water.
pub const FLATS: &str = "flats";
/// The terrain that fills the sea; blank, each hex keeps its own.
pub const SEA: &str = "sea";
/// How loosely the line follows the hexes, 0 to 1 (`field.rs`).
pub const LOOSE: &str = "looseness";
/// The lines out to sea: `none` or `ripple`.
pub const WAVES: &str = "waves";
/// The terrain drawn with hachures where the coast runs past it; blank, none. It is dry land.
pub const CLIFFS: &str = "cliffs";
/// `waves`' choices, the default first.
pub const WAVE_STYLES: &[&str] = &["ripple", "none"];

/// The coast line's width, in hex radii.
const LINE: f64 = 0.09;
/// The terrain edge's wall, its width in hex radii.
const WALL: f64 = 0.3;
/// How far out from the wall's middle the terrain edge's pale band reaches, in hex radii.
pub(crate) const BAND: f64 = 1.15;
/// The terrain edge's looseness: fixed, as close to the hexes as still shows no corner.
const WALL_LOOSE: f64 = 0.15;
/// How far out to sea each ripple runs, in hex radii from the low-water line.
pub(crate) const RIPPLES: [f64; 4] = [0.35, 0.8, 1.3, 1.9];
/// A ripple loop shorter round than this, or thinner across on average, is a speck and is
/// left out, in hex radii.
const SPECK_ROUND: f64 = 2.5;
const SPECK_ACROSS: f64 = 0.2;
/// A piece of a ripple or a tide line with ends is left out when shorter than this, in hex
/// radii.
const STUB: f64 = 1.0;
/// Half a hex name's width and height on a terrain edge's floor, in hex radii.
const NAME: (f64, f64) = (0.27, 0.13);
/// The tide lines are drawn where high and low water are this far apart, in hex radii.
const APART: f64 = 0.5;
/// Where the two broken lines of the wet sand run, from high water (0) to low (1).
const TIDES: [f64; 2] = [1.0 / 3.0, 2.0 / 3.0];
/// The breaks of the wet sand's lines, cut where a noise fixed to the paper dips: its
/// wavelength and the level under which the line is left out, and the shortest dash kept, all
/// lengths in hex radii.
const BREAK_WAVE: f64 = 0.55;
const BREAK_UNDER: f64 = -0.12;
const DASH: f64 = 0.2;
/// How far round the paper hexes are classed, in hex radii.
const REACH: f64 = 2.0;
/// How many rings a spill hex looks through for its terrain.
const RINGS: i64 = 4;

/// The layer types drawn from here.
pub(crate) fn draws_an_edge(type_name: &str) -> bool {
    type_name == "coast" || type_name == TERRAIN_EDGE.id
}

/// A coast's source is a freeform layer of its map or a base of it. Unresolved (deleted, or not set) is
/// fine: the layer stays and draws nothing.
pub fn check(n: &Node<'_>) -> Result<(), String> {
    match n.resolve(SOURCE) {
        Some(source) => can_read(n, &source),
        None => Ok(()),
    }
}

fn can_read(coast: &Node<'_>, source: &Node<'_>) -> Result<(), String> {
    if source.type_name() != "freeform" {
        return Err(match coast.type_name() {
            "coast" => "a coast reads a freeform layer",
            _ => "a terrain edge reads a freeform layer",
        }
        .into());
    }
    match coast.parent() {
        Some(map) if views::reads(&map, source) => Ok(()),
        _ if coast.type_name() == "coast" => {
            Err("a coast reads a layer of its own map or of a map it is a view of".into())
        }
        _ => Err("a terrain edge reads a layer of its own map or of a map it is a view of".into()),
    }
}

/// The topmost coast or terrain edge `map` draws that reads `source`, visible or not.
pub(crate) fn over<'a>(map: &Node<'a>, source: NodeId) -> Option<Node<'a>> {
    views::stack(map).into_iter().rfind(|l| {
        draws_an_edge(l.type_name()) && l.resolve(SOURCE).is_some_and(|s| s.id() == source)
    })
}

// --- the painted hexes -------------------------------------------------------------------

/// One painted hex, as far as the coast reads it.
#[derive(Debug, Clone, PartialEq)]
struct Painted {
    /// The id stored on the hex.
    stored: String,
    /// The setting's terrain it draws as (`Terrains::resolve`).
    terrain: String,
    /// Its own colour, when it was painted with one.
    colour: Option<[f64; 4]>,
    /// What a terrain edge draws on it.
    symbol: Symbol,
}

impl Painted {
    /// Whether a list of terrain ids names this hex: by the terrain it draws as, or by the id
    /// painted, so a list still holds after the map changes setting.
    fn listed(&self, ids: &BTreeSet<String>) -> bool {
        ids.contains(&self.terrain) || ids.contains(&self.stored)
    }
}

fn painted(source: &Node<'_>, terrains: &Terrains) -> BTreeMap<(i64, i64), Painted> {
    let mut out = BTreeMap::new();
    for chunk in source.order(CHUNKS) {
        let name = chunk.name();
        let Some((cq, cr)) = name
            .split_once('_')
            .and_then(|(a, b)| Some((a.parse::<i64>().ok()?, b.parse::<i64>().ok()?)))
        else {
            continue;
        };
        let Some(Value::Shaped(v)) = chunk.value_ref("voxels") else {
            continue;
        };
        let Ok(cells) = voxels::decode(v) else {
            continue;
        };
        for (slot, voxel) in cells.into_iter().enumerate() {
            let Some(voxel) = voxel else { continue };
            let stored = voxel["terrainId"].as_str().unwrap_or_default();
            let base = voxel["baseType"].as_str().unwrap_or_default();
            let slot = slot as i64;
            let terrain = terrains.resolve(stored, base).unwrap_or(stored);
            out.insert(
                (cq * CHUNK + slot % CHUNK, cr * CHUNK + slot / CHUNK),
                Painted {
                    stored: stored.to_string(),
                    terrain: terrain.to_string(),
                    colour: serde_json::from_value(voxel["color"].clone()).ok(),
                    symbol: terrains.symbol_of(terrain, base),
                },
            );
        }
    }
    out
}

fn text_list(n: &Node<'_>, key: &str) -> BTreeSet<String> {
    match n.value_ref(key) {
        Some(Value::Shaped(v)) => v
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| Some(t.as_str()?.to_string()))
            .collect(),
        _ => BTreeSet::new(),
    }
}

// --- the commands ------------------------------------------------------------------------

#[derive(Deserialize)]
struct LinkArgs {
    at: String,
    /// The path of the freeform layer to read.
    source: String,
}

fn can_add(d: &Doc, a: &AddArgs) -> bool {
    d.tree().at(a.at.as_str()).is_some_and(|n| {
        n.type_name() == "freeform" && views::map_for(d.tree(), &n, a.view.as_deref()).is_some()
    })
}

/// The freeform layer an edge is added on, the map it is added to and the layer it lands
/// above. In a view reading a base, that is above the edge drawn there now, so the new one is.
fn placed<'a>(d: &'a Doc, a: &AddArgs) -> Result<(Node<'a>, Node<'a>, String), Error> {
    let source = d
        .tree()
        .at(a.at.as_str())
        .filter(|n| n.type_name() == "freeform")
        .ok_or_else(|| Error::Payload(format!("{} isn't a freeform layer", a.at)))?;
    let map = views::map_for(d.tree(), &source, a.view.as_deref())
        .ok_or_else(|| Error::Payload("that map can't read it".into()))?;
    let own = source.parent().is_some_and(|p| p.id() == map.id());
    let above = over(&map, source.id())
        .filter(|_| !own)
        .map_or_else(|| a.at.clone(), |l| l.path().to_string());
    Ok((source, map, above))
}

/// What a view's coast on a base layer takes from the base's own: all but the flats, so its
/// shore is the base's high-water line.
const FROM_BASE: [&str; 5] = [INSIDE, SEA, CLIFFS, LOOSE, WAVES];

/// What `coast.add` starts a coast with: every painted terrain that isn't water is land, and
/// the setting's first water terrain is the sea.
fn starting(tree: &Tree, source: &Node<'_>, map: &Node<'_>) -> (Vec<String>, String) {
    let terrains = Terrains::of(tree, map);
    let used: BTreeSet<String> = painted(source, &terrains)
        .into_values()
        .map(|p| p.terrain)
        .collect();
    let inside = terrains
        .iter()
        .filter(|(id, base)| *base != "water" && used.contains(*id))
        .map(|(id, _)| id.to_string())
        .collect();
    let sea = terrains.first_of("water").unwrap_or_default().to_string();
    (inside, sea)
}

/// `coast.link { at, source }`: points a coast at a freeform layer of its own map. Linking to
/// the source it already has changes nothing, so it is no undo step.
fn declare_link(c: &mut Commands<MapAndTerritory>) {
    fn ok(d: &Doc, a: &LinkArgs) -> Result<(), String> {
        let coast = d
            .tree()
            .at(a.at.as_str())
            .filter(|n| draws_an_edge(n.type_name()))
            .ok_or_else(|| format!("{} isn't a coast layer or a terrain edge", a.at))?;
        let source = d
            .tree()
            .at(a.source.as_str())
            .ok_or_else(|| format!("no node at {}", a.source))?;
        can_read(&coast, &source)
    }
    c.add(
        "coast.link",
        |_| "Set Source".into(),
        |d: &Doc, p: &Json| payload::<LinkArgs>(p).is_ok_and(|a| ok(d, &a).is_ok()),
        |d: &mut Doc, p: &Json| {
            let a: LinkArgs = payload(p)?;
            ok(d, &a).map_err(Error::Payload)?;
            let coast = d.tree().at(a.at.as_str()).expect("checked");
            let source = d.tree().at(a.source.as_str()).expect("checked").id();
            let coast_id = coast.id();
            let label = if coast.type_name() == TERRAIN_EDGE.id {
                "Set Terrain Edge Source"
            } else {
                "Set Coast Source"
            };
            let same = coast.resolve(SOURCE).is_some_and(|s| s.id() == source);
            Ok(Outcome::from(
                d.edit(label, |tx| {
                    if same {
                        return Ok(());
                    }
                    tx.set_ref(coast_id, SOURCE, Ref::here(source))
                })?
                .1,
            ))
        },
    );
}

/// `coast.add { at, view? }`: a coast layer straight above the freeform layer at `at`, reading
/// it, in one edit. With `view`, it goes in that view.
pub fn declare(c: &mut Commands<MapAndTerritory>) {
    declare_link(c);
    declare_terrain_edge(c);
    c.add(
        "coast.add",
        |_| "Add Coast Layer".into(),
        |d: &Doc, p: &Json| payload::<AddArgs>(p).is_ok_and(|a| can_add(d, &a)),
        |d: &mut Doc, p: &Json| {
            let a: AddArgs = payload(p)?;
            let (source, map, above) = placed(d, &a)?;
            let (inside, sea) = starting(d.tree(), &source, &map);
            let source_id = source.id();
            // the coast the base draws over the same source, when this one is in a view of it
            let theirs: Vec<(&str, Value)> = map
                .resolve(views::BASE)
                .filter(|_| source.parent().is_some_and(|p| p.id() != map.id()))
                .and_then(|base| {
                    drawn(&base)
                        .into_iter()
                        .find(|(l, s)| l.type_name() == "coast" && s.id() == source_id)
                })
                .map(|(l, _)| {
                    FROM_BASE
                        .iter()
                        .filter_map(|&key| Some((key, l.value(key)?)))
                        .collect()
                })
                .unwrap_or_default();
            let map = map.path().to_string();
            Ok(Outcome::from(
                d.edit("Add Coast Layer", |tx| {
                    let layer = add_layer(tx, &map, &COAST, None, Some(above))?;
                    tx.set_ref(layer, SOURCE, Ref::here(source_id))?;
                    tx.set_value(layer, INSIDE, Value::Shaped(json!(inside)))?;
                    tx.set_value(layer, SEA, Value::Text(sea))?;
                    for (key, value) in theirs {
                        tx.set_value(layer, key, value)?;
                    }
                    Ok(())
                })?
                .1,
            ))
        },
    );
}

/// `terrain-edge.add { at, view? }`: a terrain edge straight above the freeform layer at `at`,
/// reading it, its floor every painted terrain that isn't water.
fn declare_terrain_edge(c: &mut Commands<MapAndTerritory>) {
    c.add(
        "terrain-edge.add",
        |_| "Add Terrain Edge Layer".into(),
        |d: &Doc, p: &Json| payload::<AddArgs>(p).is_ok_and(|a| can_add(d, &a)),
        |d: &mut Doc, p: &Json| {
            let a: AddArgs = payload(p)?;
            let (source, map, above) = placed(d, &a)?;
            let (inside, _) = starting(d.tree(), &source, &map);
            let (map, source_id) = (map.path().to_string(), source.id());
            Ok(Outcome::from(
                d.edit("Add Terrain Edge Layer", |tx| {
                    let layer = add_layer(tx, &map, &TERRAIN_EDGE, None, Some(above))?;
                    tx.set_ref(layer, SOURCE, Ref::here(source_id))?;
                    tx.set_value(layer, INSIDE, Value::Shaped(json!(inside)))
                })?
                .1,
            ))
        },
    );
}

// --- what is drawn -----------------------------------------------------------------------

/// The coasts and terrain edges of `map` that are drawn, each with its source: of the visible
/// ones reading a layer, only the topmost.
pub(crate) fn drawn<'a>(map: &Node<'a>) -> Vec<(Node<'a>, Node<'a>)> {
    let mut taken = BTreeSet::new();
    let mut out = Vec::new();
    for layer in views::stack(map).into_iter().rev() {
        if !draws_an_edge(layer.type_name()) || layer.value("visible") == Some(Value::Bool(false)) {
            continue;
        }
        let Some(source) = layer.resolve(SOURCE) else {
            continue;
        };
        if source.type_name() == "freeform" && taken.insert(source.id().to_string()) {
            out.push((layer, source));
        }
    }
    out
}

/// Everything a coast's shape depends on. Two equal inputs draw the same.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Inputs {
    pub(crate) grid: Grid,
    pub(crate) hand: Hand,
    pub(crate) seed: String,
    looseness: f64,
    ripple: bool,
    /// A terrain edge's wall and band, in place of a coast's line.
    wall: bool,
    inside: BTreeSet<String>,
    flats: BTreeSet<String>,
    sea: Option<String>,
    /// None or one id: a set, to be matched as `inside` is.
    cliffs: BTreeSet<String>,
    painted: BTreeMap<(i64, i64), Painted>,
    /// The base's flats, for a view's coast that leaves them under water (`under`).
    under: Hexes,
}

impl Default for Inputs {
    fn default() -> Self {
        Self {
            grid: Grid {
                size: 1.0,
                flat: false,
                paper: (0.0, 0.0),
            },
            hand: Hand::Clean,
            seed: String::new(),
            looseness: LOOSENESS,
            ripple: true,
            wall: false,
            inside: BTreeSet::new(),
            flats: BTreeSet::new(),
            sea: None,
            cliffs: BTreeSet::new(),
            painted: BTreeMap::new(),
            under: Hexes::new(),
        }
    }
}

impl Inputs {
    fn listed(&self, ids: &BTreeSet<String>) -> Hexes {
        self.painted
            .iter()
            .filter(|(_, p)| p.listed(ids))
            .map(|(&h, _)| h)
            .collect()
    }

    /// The hexes dry at high water: a cliff is dry land, ticked or not.
    fn core(&self) -> Hexes {
        let cliffs = self.listed(&self.cliffs);
        self.listed(&self.inside).union(&cliffs).copied().collect()
    }

    /// The flats' hexes, or for a coast with none the ones it was given as `under`.
    fn fringe(&self) -> Hexes {
        let own: Hexes = self
            .listed(&self.flats)
            .difference(&self.core())
            .copied()
            .collect();
        if own.is_empty() {
            self.under.clone()
        } else {
            own
        }
    }
}

/// The flats of the coast the base draws over `source`, for a view's coast with none and the
/// same dry land. Loops are smoothed with what lies beside them, so only measured with those
/// flats is the view's shore the base's high-water line.
fn under(tree: &Tree, mine: &Inputs, source: &Node<'_>, map: &Node<'_>) -> Hexes {
    let theirs = map
        .resolve(views::BASE)
        .filter(|_| source.parent().is_some_and(|p| p.id() != map.id()))
        .and_then(|base| {
            drawn(&base)
                .into_iter()
                .find(|(l, s)| l.type_name() == "coast" && s.id() == source.id())
                .map(|(l, s)| inputs_of(tree, &l, &s, &base))
        });
    theirs
        .filter(|base| base.core() == mine.core())
        .map(|base| base.fringe())
        .unwrap_or_default()
}

/// The inputs of the coast `layer`, reading `source`, on `map`.
pub(crate) fn inputs_of(
    tree: &Tree,
    layer: &Node<'_>,
    source: &Node<'_>,
    map: &Node<'_>,
) -> Inputs {
    let terrains = Terrains::of(tree, map);
    let grid = views::anchor(map, "hexgrid");
    let size = match grid.as_ref().and_then(|g| g.value("size")) {
        Some(Value::Float(f)) => f,
        Some(Value::Int(i)) => i as f64,
        _ => 16.0,
    };
    let paper = print::paper_size(print::paper_of(map).as_ref());
    let asked = match layer.value("sea") {
        Some(Value::Text(t)) => t,
        _ => String::new(),
    };
    // a sea the setting lacks, after a change of setting, is its first water
    let sea = if asked.is_empty() {
        None
    } else if terrains.base_of(&asked).is_some() {
        Some(asked)
    } else {
        terrains.first_of("water").map(str::to_string)
    };
    let mut painted = painted(source, &terrains);
    let inside = text_list(layer, INSIDE);
    let flats = text_list(layer, FLATS);
    let cliffs: BTreeSet<String> = match layer.value(CLIFFS) {
        Some(Value::Text(t)) if !t.is_empty() => [t].into(),
        _ => BTreeSet::new(),
    };
    // under a poured sea what else is painted never shows, so it doesn't count
    if sea.is_some() {
        painted.retain(|_, p| p.listed(&inside) || p.listed(&flats) || p.listed(&cliffs));
    }
    // a terrain edge has none of the coast's other values, so sea, flats and cliffs are blank
    let wall = layer.type_name() == TERRAIN_EDGE.id;
    let mut out = Inputs {
        under: Hexes::new(),
        wall,
        grid: Grid {
            size: size.max(4.0),
            flat: grid.as_ref().is_some_and(
                |g| matches!(g.value("orientation"), Some(Value::Choice(c)) if c == "flat"),
            ),
            paper: (paper.w, paper.h),
        },
        hand: match map.value("hand") {
            Some(Value::Choice(c)) if c == "drawn" => Hand::Drawn,
            Some(Value::Choice(c)) if c == "scratched" => Hand::Scratched,
            _ => Hand::Clean,
        },
        seed: source.id().to_string(),
        looseness: match layer.value(LOOSE) {
            _ if wall => WALL_LOOSE,
            Some(Value::Float(f)) => f,
            Some(Value::Int(i)) => i as f64,
            _ => LOOSENESS,
        },
        // a coast saved before there were waves takes the default, as looseness does
        ripple: !wall && !matches!(layer.value(WAVES), Some(Value::Choice(c)) if c == "none"),
        inside,
        flats,
        sea,
        cliffs,
        painted,
    };
    if !wall && out.flats.is_empty() {
        out.under = under(tree, &out, source, map);
    }
    out
}

/// What a region's hex is filled with.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fill {
    pub terrain_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[f64; 4]>,
}

/// A line of cubic curves in paper px: `x, y`, then `c1x, c1y, c2x, c2y, x, y` for each
/// curve. A closed one's last curve ends where it began.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Curve {
    pub closed: bool,
    pub points: Vec<f32>,
}

/// One region: its hexes, own and spill, as parallel arrays (`fill[i]` indexes the coast's
/// `fills`), and the path that clips them, filled even-odd. The sea has none.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Region {
    pub q: Vec<i32>,
    pub r: Vec<i32>,
    pub fill: Vec<u16>,
    pub path: Vec<Curve>,
}

/// A terrain edge's floor: what the grid and the hex names are kept to.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Floor {
    /// The inner side of the wall. Filled nonzero it is the floor, and several floors' paths
    /// filled together are their union: outer loops run one way round and holes the other.
    pub path: Vec<Curve>,
    /// The floor's hexes, as parallel arrays.
    pub q: Vec<i32>,
    pub r: Vec<i32>,
    /// How far each hex's name moves from its usual place, in paper px, to clear the wall.
    pub dx: Vec<f32>,
    pub dy: Vec<f32>,
}

/// What one coast layer draws.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Coast {
    /// Changes whenever the inputs do: what the webview keys the layer's drawing on.
    pub key: String,
    /// The freeform layer it reads, which draws no fill of its own while this is here.
    pub source: String,
    pub fills: Vec<Fill>,
    pub sea: Region,
    pub flats: Region,
    pub land: Region,
    /// The coast line: the low-water edge.
    pub line: Vec<Curve>,
    /// The scratched hand's second go over the line, thinner.
    pub again: Vec<Curve>,
    /// The line's width in paper px.
    pub width: f64,
    /// The lines out to sea, the nearest to the coast first. Empty with `waves` at none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ripples: Vec<Vec<Curve>>,
    /// The high-water line, where the flats part it from the coast line.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tide: Vec<Curve>,
    /// The wet sand's broken lines, each dash a curve of its own.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub broken: Vec<Curve>,
    /// The cliff hachures, or a terrain edge's all round, `cliffs::STRIDE` numbers to a stroke.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hachures: Vec<f32>,
    /// A terrain edge's band: what is inside it, even-odd, is paper under the floor.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub band: Vec<Curve>,
    /// A terrain edge's floor; a coast has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub floor: Option<Floor>,
    /// Each terrain's symbol across a terrain edge's floor (`marks.rs`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Curve>,
    /// The few outside its wall.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub strays: Vec<Curve>,
    #[serde(skip)]
    inputs: Inputs,
}

impl Coast {
    pub(crate) fn inputs(&self) -> &Inputs {
        &self.inputs
    }
}

const LAND: usize = 0;
const FLAT: usize = 1;
const WATER: usize = 2;

pub(crate) fn derive(source: String, inputs: Inputs) -> Coast {
    let mut out = Coast {
        key: format!("{:016x}", fnv1a64(&format!("{inputs:?}"))),
        source,
        width: (if inputs.wall { WALL } else { LINE } * inputs.grid.size * 100.0).round() / 100.0,
        ..Coast::default()
    };
    let grid = inputs.grid;
    let cliff = inputs.listed(&inputs.cliffs);
    let core = inputs.core();
    let fringe: Hexes = inputs
        .listed(&inputs.flats)
        .difference(&core)
        .copied()
        .collect();
    let union: Hexes = core.union(&fringe).copied().collect();
    // the scratched hand's second line is a field of its own, measured beside the others
    // a wall has no flats, and its stone is lumpy
    let of = if inputs.wall {
        Field::walled
    } else {
        Field::of
    };
    let ((high, low), again) = std::thread::scope(|s| {
        let again = (inputs.hand == Hand::Scratched).then(|| {
            s.spawn(|| {
                let seed = format!("{}:again", inputs.seed);
                of(grid, &union, inputs.hand, &seed, inputs.looseness)
            })
        });
        let both = if inputs.wall {
            let wall = of(grid, &core, inputs.hand, &inputs.seed, inputs.looseness);
            (wall.clone(), wall)
        } else {
            let (high, low) = Field::nested(
                grid,
                &core,
                &inputs.fringe(),
                inputs.hand,
                &inputs.seed,
                inputs.looseness,
            );
            if fringe.is_empty() {
                (high.clone(), high)
            } else {
                (high, low)
            }
        };
        (both, again.map(joined))
    });

    let reach = REACH * grid.size;
    let dry = Classes::of(grid, &core, reach);
    let wet = Classes::of(grid, &union, reach);
    let region_of = |h: (i64, i64)| {
        if dry.contains(h) {
            LAND
        } else if wet.contains(h) {
            FLAT
        } else {
            WATER
        }
    };

    // the hexes each region holds of its own
    let mut fills: Vec<Fill> = Vec::new();
    let mut index = |fill: Fill| -> u16 {
        let at = fills.iter().position(|f| *f == fill).unwrap_or_else(|| {
            fills.push(fill);
            fills.len() - 1
        });
        at as u16
    };
    let fill_of = |p: &Painted| Fill {
        terrain_id: p.terrain.clone(),
        color: p.colour,
    };
    let near = |h: (i64, i64), by: f64| {
        let (x, y) = grid.centre(h);
        (-by..=grid.paper.0 + by).contains(&x) && (-by..=grid.paper.1 + by).contains(&y)
    };
    let all: Hexes = inputs.painted.keys().copied().collect();
    let mut own: [BTreeMap<(i64, i64), u16>; 3] = Default::default();
    for (h, _) in wet.iter().filter(|&(h, _)| near(h, reach)) {
        let region = region_of(h);
        let set = match region {
            LAND => &core,
            FLAT => &fringe,
            _ => &all,
        };
        let fill = match (&inputs.sea, region) {
            (Some(sea), WATER) => Some(Fill {
                terrain_id: sea.clone(),
                color: None,
            }),
            _ => Classes::stand_in(grid, set, h).map(|n| fill_of(&inputs.painted[&n])),
        };
        if let Some(fill) = fill {
            own[region].insert(h, index(fill));
        }
    }

    // the hexes each region's clip reaches into
    let mut reached: [Hexes; 3] = Default::default();
    let (cols, rows) = low.size();
    let beyond = STEP as f32;
    for row in 0..rows {
        for col in 0..cols {
            let (x, y) = high.position(col, row);
            if !(-STEP..=grid.paper.0 + STEP).contains(&x)
                || !(-STEP..=grid.paper.1 + STEP).contains(&y)
            {
                continue;
            }
            let (h, l) = (high.sample(col, row), low.sample(col, row));
            let hex = grid.hex_at(x, y);
            if h < beyond {
                reached[LAND].insert(hex);
            }
            if !fringe.is_empty() && l < beyond && h > -beyond {
                reached[FLAT].insert(hex);
            }
            if l > -beyond {
                reached[WATER].insert(hex);
            }
        }
    }

    let mut regions: [Region; 3] = Default::default();
    for (i, region) in regions.iter_mut().enumerate() {
        let mine = &own[i];
        let mut spill = std::mem::take(&mut reached[i]);
        for &(q, r) in mine.keys() {
            spill.extend(NEIGHBOURS.iter().map(|d| (q + d.0, r + d.1)));
        }
        let mut hexes = mine.clone();
        for h in spill {
            // lent only across a region's edge: its own unpainted sea stays empty
            if !mine.contains_key(&h) && region_of(h) != i {
                if let Some(fill) = lent(grid, mine, h) {
                    hexes.insert(h, fill);
                }
            }
        }
        // only those that show on the paper
        for ((q, r), fill) in hexes.into_iter().filter(|&(h, _)| near(h, grid.size)) {
            region.q.push(q as i32);
            region.r.push(r as i32);
            region.fill.push(fill);
        }
    }
    let [mut land, mut flats, sea] = regions;

    let edge = low.contours(0.0);
    let line = curves(&edge);
    if fringe.is_empty() {
        flats = Region::default();
        land.path = line.clone();
    } else {
        flats.path = line.clone();
        land.path = curves(&high.contours(0.0));
    }
    if let Some(again) = again {
        out.again = curves(&again.contours(0.0));
    }
    if inputs.wall {
        // signed, so this is the outer side alone
        let open = low.halved().from_line(&edge);
        out.band = curves(&open.contours(BAND * grid.size));
        // from the first line alone; the scratched hand's second go has no strokes
        let floor = Classes::of(grid, &core, reach);
        out.hachures = rock(&high, &open, grid, &floor, &inputs.seed);

        // the floor stops at the wall's inner side, so nothing kept to it rides onto the wall
        let mut inner = open.contours(-WALL / 2.0 * grid.size);
        wind(&mut inner);
        let mut kept = Floor {
            path: curves(&inner),
            ..Floor::default()
        };
        let mut names = BTreeMap::new();
        for &h in core.iter().filter(|&&h| near(h, grid.size)) {
            let (x, y) = grid.centre(h);
            let (x, y) = (x, y - coords::ANCHOR * grid.size);
            let (dx, dy) = clear_of_wall(&open, (x, y), grid.size);
            names.insert(h, (x + dx, y + dy));
            kept.q.push(h.0 as i32);
            kept.r.push(h.1 as i32);
            kept.dx.push(dx as f32);
            kept.dy.push(dy as f32);
        }
        out.floor = Some(kept);
        // by symbol and not by terrain, so waves run on from one water to the next
        let mut marked: BTreeMap<Symbol, Hexes> = BTreeMap::new();
        for (&h, p) in &inputs.painted {
            marked.entry(p.symbol).or_default().insert(h);
        }
        let clear = BAND * grid.size;
        for (symbol, hexes) in marked {
            let inside: Hexes = hexes.intersection(&core).copied().collect();
            let on_floor = marks::across(symbol, &open, grid, &inside, &names, &inputs.seed);
            out.marks.extend(curves(&on_floor));
            let outside: Hexes = hexes.difference(&core).copied().collect();
            let few = marks::strays(symbol, &open, grid, &outside, clear, &inputs.seed);
            out.strays.extend(curves(&few));
        }
    }
    if inputs.ripple {
        out.ripples = ripples(&low, &edge, grid.size);
    }
    if !fringe.is_empty() {
        (out.tide, out.broken) = wet_sand(&high, &low, grid.size, &inputs.seed);
    }
    if !cliff.is_empty() {
        // along the high-water line, which is the coast line where no flats lie at the foot
        let cliff = Classes::of(grid, &cliff, reach);
        out.hachures = hachures(&high, grid, &dry, &cliff, &inputs.seed);
    }
    out.fills = fills;
    out.sea = sea;
    out.flats = flats;
    out.land = land;
    out.line = line;
    out.inputs = inputs;
    out
}

/// The shortest move that takes a name at `(x, y)` off the wall, down or to a side, in paper
/// px: none where it is clear already, or where nowhere near is.
fn clear_of_wall(wall: &Field, (x, y): (f64, f64), size: f64) -> (f64, f64) {
    let most = -(WALL / 2.0 + 0.02) * size;
    let fits = |x: f64, y: f64| {
        [-NAME.0, 0.0, NAME.0].iter().all(|&a| {
            [-NAME.1, NAME.1]
                .iter()
                .all(|&b| wall.at(x + a * size, y + b * size) <= most)
        })
    };
    if fits(x, y) {
        return (0.0, 0.0);
    }
    let step = 0.05 * size;
    let mut best: Option<(f64, f64)> = None;
    for down in 0..=14 {
        for across in -10..=10 {
            let by = (f64::from(across) * step, f64::from(down) * step);
            if best.is_none_or(|b| by.0.hypot(by.1) < b.0.hypot(b.1)) && fits(x + by.0, y + by.1) {
                best = Some(by);
            }
        }
    }
    best.unwrap_or_default()
}

/// Turns each loop so that one inside an even number of others runs one way round, and one
/// inside an odd number the other: filled nonzero, several such sets are then their union.
fn wind(loops: &mut [Path]) {
    let points: Vec<Vec<(f64, f64)>> = loops.iter().map(pairs).collect();
    for (i, path) in loops.iter_mut().enumerate() {
        let (x, y) = points[i][0];
        let mut hole = false;
        for (j, other) in points.iter().enumerate() {
            let mut a = other[other.len() - 1];
            for &b in other {
                if i != j
                    && (a.1 > y) != (b.1 > y)
                    && x < a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1)
                {
                    hole = !hole;
                }
                a = b;
            }
        }
        let mut twice = 0.0;
        let mut a = points[i][points[i].len() - 1];
        for &b in &points[i] {
            twice += a.0 * b.1 - b.0 * a.1;
            a = b;
        }
        if (twice < 0.0) != hole {
            path.points = points[i]
                .iter()
                .rev()
                .flat_map(|p| [p.0 as f32, p.1 as f32])
                .collect();
        }
    }
}

/// The ripples: lines at each of `RIPPLES` out from `edge`, the low-water line.
fn ripples(low: &Field, edge: &[Path], size: f64) -> Vec<Vec<Curve>> {
    let open = low.halved().from_line(edge);
    RIPPLES
        .iter()
        .map(|level| {
            let mut paths = open.contours(level * size);
            paths.retain(|p| reads(p, size));
            curves(&paths)
        })
        .collect()
}

/// Whether a line is big enough to read as one.
fn reads(path: &Path, size: f64) -> bool {
    let points = pairs(path);
    let n = points.len();
    let sides = if path.closed { n } else { n - 1 };
    let (mut length, mut twice) = (0.0, 0.0);
    for i in 0..sides {
        let (a, b) = (points[i], points[(i + 1) % n]);
        length += (b.0 - a.0).hypot(b.1 - a.1);
        twice += a.0 * b.1 - b.0 * a.1;
    }
    if path.closed {
        length >= SPECK_ROUND * size && f64::abs(twice) / length >= SPECK_ACROSS * size
    } else {
        length >= STUB * size
    }
}

fn pairs(path: &Path) -> Vec<(f64, f64)> {
    path.points
        .chunks(2)
        .map(|c| (f64::from(c[0]), f64::from(c[1])))
        .collect()
}

/// The high-water line and the broken lines between it and low water.
fn wet_sand(high: &Field, low: &Field, size: f64, seed: &str) -> (Vec<Curve>, Vec<Curve>) {
    // the high-water line runs on into the coast line, so it has no loose ends short of it
    let met = (LINE * size) as f32;
    let edge = high.zip(low, |h, l| if h - l > met { h } else { f32::NAN });
    let mut tide = edge.contours(0.0);
    tide.retain(|p| reads(p, size));
    let apart = (APART * size) as f32;
    let share = high.halved().zip(&low.halved(), |h, l| {
        if h >= 0.0 && l < 0.0 && h - l > apart {
            h / (h - l)
        } else {
            f32::NAN
        }
    });
    let noise = Perlin::new(&format!("{seed}:breaks"));
    let broken: Vec<Path> = TIDES
        .iter()
        .flat_map(|&t| share.contours(t))
        .filter(|p| reads(p, size))
        .flat_map(|p| dashes(&p, &noise, size))
        .collect();
    (curves(&tide), curves(&broken))
}

/// `path` cut into dashes where the noise, fixed to the paper, is high enough. The breaks stay
/// where they are however long the line is and wherever it starts, so none crawls along it
/// when the coast changes somewhere else.
fn dashes(path: &Path, noise: &Perlin, size: f64) -> Vec<Path> {
    /// Between the points tried, in paper px.
    const EVERY: f64 = 1.0;
    let mut points = pairs(path);
    if path.closed {
        points.push(points[0]);
    }
    let wave = BREAK_WAVE * size;
    let mut out = Vec::new();
    let mut dash: Vec<(f64, f64)> = Vec::new();
    let mut end = |dash: &mut Vec<(f64, f64)>| {
        let long: f64 = dash
            .windows(2)
            .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
            .sum();
        if long >= DASH * size {
            // every third point is plenty for a curve this short
            let kept = dash
                .iter()
                .enumerate()
                .filter(|&(i, _)| i % 3 == 0 || i + 1 == dash.len());
            out.push(Path {
                closed: false,
                points: kept.flat_map(|(_, p)| [p.0 as f32, p.1 as f32]).collect(),
            });
        }
        dash.clear();
    };
    for side in points.windows(2) {
        let (a, b) = (side[0], side[1]);
        let steps = ((b.0 - a.0).hypot(b.1 - a.1) / EVERY).ceil().max(1.0) as usize;
        for k in 0..steps {
            let t = k as f64 / steps as f64;
            let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            if noise.noise_2d(p.0 / wave, p.1 / wave) > BREAK_UNDER {
                dash.push(p);
            } else {
                end(&mut dash);
            }
        }
    }
    end(&mut dash);
    out
}

/// The fill a spill hex borrows: that of the region's nearest own hex, and of several as near,
/// the commonest.
fn lent(grid: Grid, own: &BTreeMap<(i64, i64), u16>, (q, r): (i64, i64)) -> Option<u16> {
    let (x, y) = grid.centre((q, r));
    let mut best = f64::MAX;
    let mut at: Vec<u16> = Vec::new();
    for dq in -RINGS..=RINGS {
        for dr in (-RINGS).max(-dq - RINGS)..=RINGS.min(-dq + RINGS) {
            let h = (q + dq, r + dr);
            let Some(&fill) = own.get(&h) else { continue };
            let (hx, hy) = grid.centre(h);
            let d = (hx - x).hypot(hy - y);
            if d < best - 0.01 {
                best = d;
                at.clear();
            }
            if d < best + 0.01 {
                at.push(fill);
            }
        }
    }
    let count = |f: u16| at.iter().filter(|&&a| a == f).count();
    at.iter()
        .copied()
        .max_by_key(|&f| (count(f), std::cmp::Reverse(f)))
}

/// How far a curve's control point may stand off the straight line between its ends, in paper
/// px. The points are dense wherever the line bends, so only an overshoot goes further: a long
/// straight run into a sharp turn would otherwise swell by tens of px.
const STRAY: f64 = 2.0;

/// Each path as curves through its points (centripetal Catmull-Rom, which makes no loops, with
/// its handles kept near the straight line), so no facet shows however far it is enlarged.
pub(crate) fn curves(paths: &[Path]) -> Vec<Curve> {
    paths.iter().map(curve).collect()
}

fn curve(path: &Path) -> Curve {
    let points: Vec<(f64, f64)> = path
        .points
        .chunks(2)
        .map(|c| (f64::from(c[0]), f64::from(c[1])))
        .collect();
    let n = points.len();
    let at = |i: isize| {
        if path.closed {
            points[i.rem_euclid(n as isize) as usize]
        } else {
            points[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let tenth = |v: f64| (v * 10.0).round() as f32 / 10.0;
    let mut out = vec![tenth(at(0).0), tenth(at(0).1)];
    let segments = if path.closed { n } else { n - 1 };
    for i in 0..segments as isize {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        // the square root of a side's length, and its square
        let knot = |a: (f64, f64), b: (f64, f64)| {
            let square = (b.0 - a.0).hypot(b.1 - a.1);
            (square.sqrt(), square)
        };
        // the control point beside `near`, from the point before it and the one after `near`
        let control = |before: (f64, f64), near: (f64, f64), after: (f64, f64)| {
            let ((d1, s1), (d2, s2)) = (knot(before, near), knot(p1, p2));
            if d1 < 1e-6 || d2 < 1e-6 {
                return near;
            }
            let mix = |b: f64, n: f64, a: f64| {
                (s1 * a - s2 * b + (2.0 * s1 + 3.0 * d1 * d2 + s2) * n) / (3.0 * d1 * (d1 + d2))
            };
            (
                mix(before.0, near.0, after.0),
                mix(before.1, near.1, after.1),
            )
        };
        // shortened towards its end, so the curve still runs smoothly through the point
        let held = |c: (f64, f64), end: (f64, f64)| {
            let (dx, dy) = (p2.0 - p1.0, p2.1 - p1.1);
            let off = ((c.0 - end.0) * dy - (c.1 - end.1) * dx).abs() / dx.hypot(dy).max(1e-6);
            let by = (STRAY / off).min(1.0);
            (end.0 + (c.0 - end.0) * by, end.1 + (c.1 - end.1) * by)
        };
        let c1 = held(control(p0, p1, p2), p1);
        let c2 = held(control(p3, p2, p1), p2);
        for v in [c1.0, c1.1, c2.0, c2.1, p2.0, p2.1] {
            out.push(tenth(v));
        }
    }
    Curve {
        closed: path.closed,
        points: out,
    }
}
