//! The hatch layer (epic 35): a layer that reads a freeform layer on the same map and hatches
//! every hex painted on it. This file is the kind's rule: the `source` check, `hatch.add` and
//! the style each terrain hatches in. It draws nothing; the adapter does (story 3b).
//!
//! The style table is keyed by palette node id, then terrain id, because the cascade from a
//! map to its palette is the webview's (`palette.rs`). Each palette's table also holds the five
//! base types as keys: with no palette they are the terrains, and `plains` marks a cell the
//! webview can't resolve to a terrain (`resolveTerrain`).

use std::collections::BTreeMap;

use rhizome_core::{Node, Ref, Tree, Value};
use rhizome_pom::{payload, Commands, Document, Outcome};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::coast;
use super::commands::add_layer;
use super::freeform::{chunk_name, locate, CHUNKS};
use super::kinds::{BASE_TYPES, HATCH};
use super::noise;
use super::palette::{base_type_of, terrains_of};
use super::views;
use super::voxels;
use super::MapAndTerritory;

type Doc = Document<MapAndTerritory>;

/// The reference key to the freeform layer this one hatches.
pub const SOURCE: &str = "source";

/// The hexes taken out of the hatching: a sorted, duplicate-free list of `{ q, r }`, empty
/// meaning every painted hex of the source hatches. Kept as a value of the layer, apart from
/// the source's hexes, so it survives the source being repainted and (story 7) sits beside the
/// layer's own chunks once it is disconnected.
pub const EXCLUDED: &str = "excluded";

/// A hatch layer's source is a freeform layer or a Hex Noise layer on the same map, in either
/// mode. Unresolved (deleted, or not set) is fine: the layer stays and draws nothing.
pub fn check(n: &Node<'_>) -> Result<(), String> {
    let Some(source) = n.resolve(SOURCE) else {
        return Ok(());
    };
    if !matches!(source.type_name(), "freeform" | "hex-noise") {
        return Err("a hatch layer hatches a freeform or hex noise layer".into());
    }
    in_reach(n, &source)
}

fn in_reach(hatch: &Node<'_>, source: &Node<'_>) -> Result<(), String> {
    match hatch.parent() {
        Some(map) if views::reads(&map, source) => Ok(()),
        _ => Err("a hatch layer reads a layer of its own map or of a map it is a view of".into()),
    }
}

#[derive(Deserialize)]
struct AtArgs {
    at: String,
}

/// What an add takes: the source layer, and the view it was chosen in (`views::map_for`).
#[derive(Deserialize)]
pub(crate) struct AddArgs {
    pub(crate) at: String,
    #[serde(default)]
    pub(crate) view: Option<String>,
}

/// Whether a layer is one a hatch layer can be given as a source: a freeform layer, or a Hex
/// Noise layer. Paint mode hatches the terrain it paints; shape mode hatches as shading.
fn can_source(n: &Node<'_>) -> bool {
    matches!(n.type_name(), "freeform" | "hex-noise")
}

/// A shape-mode Hex Noise layer: its hexes carry a tone, not terrain or colour, so there is
/// nothing a hatch layer's own chunks could hold in its place.
fn is_shading(n: &Node<'_>) -> bool {
    n.type_name() == "hex-noise" && !noise::is_paint(n)
}

#[derive(Deserialize)]
struct HexesArgs {
    at: String,
    /// The same hexes as `freeform.paint` takes (`{ q, r, .. }`); other keys are ignored.
    hexes: Vec<Hex>,
}

#[derive(Deserialize)]
struct Hex {
    q: i64,
    r: i64,
}

fn is_hatch(d: &Doc, at: &str) -> bool {
    d.tree().at(at).is_some_and(|n| n.type_name() == "hatch")
}

/// A hatch layer's excluded hexes, as a set.
fn excluded_of(n: &Node<'_>) -> std::collections::BTreeSet<(i64, i64)> {
    match n.value_ref(EXCLUDED) {
        Some(Value::Shaped(v)) => v
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|h| Some((h.get("q")?.as_i64()?, h.get("r")?.as_i64()?)))
            .collect(),
        _ => Default::default(),
    }
}

fn excluded_value(set: &std::collections::BTreeSet<(i64, i64)>) -> Value {
    Value::Shaped(Json::Array(
        set.iter()
            .map(|&(q, r)| serde_json::json!({ "q": q, "r": r }))
            .collect(),
    ))
}

/// `hatch.exclude` and `hatch.include { at, hexes }`: take hexes out of the hatching or put
/// them back. A hex the source hasn't painted can be excluded too: it stays out if painted
/// later. A change that moves nothing is no undo step.
fn declare_brush(
    c: &mut Commands<MapAndTerritory>,
    id: &'static str,
    label: &'static str,
    out: bool,
) {
    c.add(
        id,
        move |_| label.into(),
        |d: &Doc, p: &Json| payload::<HexesArgs>(p).is_ok_and(|a| is_hatch(d, &a.at)),
        move |d: &mut Doc, p: &Json| {
            let a: HexesArgs = payload(p)?;
            let layer = match d.tree().at(a.at.as_str()) {
                Some(n) if n.type_name() == "hatch" => n.id(),
                _ => {
                    return Err(rhizome_pom::Error::Payload(format!(
                        "{} isn't a hatch layer",
                        a.at
                    )))
                }
            };
            Ok(Outcome::from(
                d.edit(label, |tx| {
                    let mut set = tx.at(layer).map(|n| excluded_of(&n)).unwrap_or_default();
                    let was = set.clone();
                    for h in &a.hexes {
                        if out {
                            set.insert((h.q, h.r));
                        } else {
                            set.remove(&(h.q, h.r));
                        }
                    }
                    if set != was {
                        tx.set_value(layer, EXCLUDED, excluded_value(&set))?;
                    }
                    Ok(())
                })?
                .1,
            ))
        },
    );
}

/// The chunks a hatch layer copies from its source: a freeform layer's voxels cloned whole
/// (terrain and colour) in its chunk order, so the copy matches cell for cell; a rhizome paste
/// would remap here-references and re-id nodes for nothing. A paint-mode Hex Noise layer's are
/// the hexes it covers, from the same derivation the projection uses, each in the noise's
/// resolved terrain (`noise::terrain_of`). A noise layer in shape mode hatches nothing, so
/// copies nothing.
fn chunks_of(tree: &Tree, source: &Node<'_>) -> Vec<(String, Value)> {
    if source.type_name() != "hex-noise" {
        return source
            .order(CHUNKS)
            .iter()
            .filter_map(|c| Some((c.name().to_string(), c.value("voxels")?)))
            .collect();
    }
    let Some(map) = source.parent().filter(|_| noise::is_paint(source)) else {
        return Vec::new();
    };
    let cells = noise::derive(noise::inputs_of(source, &map));
    let id = noise::terrain_of(tree, source, &map);
    // the voxel `freeform.paint` would store; no base type only when the palette has no terrain
    let voxel = match base_type_of(tree, &map, &id) {
        Some(base) => serde_json::json!({ "terrainId": id, "baseType": base }),
        None => serde_json::json!({ "terrainId": id }),
    };
    let mut grids: BTreeMap<(i64, i64), voxels::Grid> = BTreeMap::new();
    for (&q, &r) in cells.q.iter().zip(&cells.r) {
        let (chunk, slot) = locate(i64::from(q), i64::from(r));
        grids.entry(chunk).or_insert_with(voxels::empty_grid)[slot] = Some(voxel.clone());
    }
    grids
        .into_iter()
        .map(|((cq, cr), grid)| (chunk_name(cq, cr), Value::Shaped(voxels::encode(&grid))))
        .collect()
}

/// `hatch.disconnect { at }`: copies the source's painted hexes into chunks of the hatch layer's
/// own (`chunks_of`) and clears `source`, in one edit. `excluded` stays as it is. Only a layer
/// whose source resolves can be disconnected, and not one shading from a shape-mode noise layer.
fn declare_disconnect(c: &mut Commands<MapAndTerritory>) {
    c.add(
        "hatch.disconnect",
        |_| "Disconnect Hatch Layer".into(),
        |d: &Doc, p: &Json| {
            payload::<AtArgs>(p).is_ok_and(|a| {
                d.tree().at(a.at.as_str()).is_some_and(|n| {
                    n.type_name() == "hatch" && n.resolve(SOURCE).is_some_and(|s| !is_shading(&s))
                })
            })
        },
        |d: &mut Doc, p: &Json| {
            let a: AtArgs = payload(p)?;
            let not_linked =
                || rhizome_pom::Error::Payload(format!("{} isn't a linked hatch layer", a.at));
            let layer = d
                .tree()
                .at(a.at.as_str())
                .filter(|n| n.type_name() == "hatch")
                .ok_or_else(not_linked)?;
            let source = layer
                .resolve(SOURCE)
                .filter(|s| !is_shading(s))
                .ok_or_else(not_linked)?;
            let layer_id = layer.id();
            let copies = chunks_of(d.tree(), &source);
            Ok(Outcome::from(
                d.edit("Disconnect Hatch Layer", |tx| {
                    for (name, voxels) in copies {
                        let id = tx.add(layer_id, "chunk", &name)?;
                        tx.append_to_order(layer_id, CHUNKS, id)?;
                        tx.set_value(id, "voxels", voxels)?;
                    }
                    tx.clear_ref(layer_id, SOURCE)
                })?
                .1,
            ))
        },
    );
}

#[derive(Deserialize)]
struct LinkArgs {
    at: String,
    /// The path of the freeform layer to hatch.
    source: String,
}

/// `hatch.link { at, source }` (story 10): points a hatch layer at a freeform layer (or, story
/// 11b and 12, a Hex Noise layer in either mode) of its own map and drops the layer's own chunks (the ones Disconnect copied in), in one edit.
/// `excluded` stays as it is, so the hexes taken out survive a re-link. Linking to the source
/// it already has is accepted and changes nothing, so it is no undo step.
fn declare_link(c: &mut Commands<MapAndTerritory>) {
    fn ok(d: &Doc, a: &LinkArgs) -> Result<(), String> {
        let layer = d
            .tree()
            .at(a.at.as_str())
            .filter(|n| n.type_name() == "hatch")
            .ok_or_else(|| format!("{} isn't a hatch layer", a.at))?;
        let source = d
            .tree()
            .at(a.source.as_str())
            .filter(can_source)
            .ok_or_else(|| {
                "a hatch layer hatches a freeform layer or a hex noise layer".to_string()
            })?;
        in_reach(&layer, &source)
    }
    c.add(
        "hatch.link",
        |_| "Set Hatch Source".into(),
        |d: &Doc, p: &Json| payload::<LinkArgs>(p).is_ok_and(|a| ok(d, &a).is_ok()),
        |d: &mut Doc, p: &Json| {
            let a: LinkArgs = payload(p)?;
            ok(d, &a).map_err(rhizome_pom::Error::Payload)?;
            let layer = d.tree().at(a.at.as_str()).expect("checked");
            let source = d.tree().at(a.source.as_str()).expect("checked").id();
            let layer_id = layer.id();
            let same = layer.resolve(SOURCE).is_some_and(|s| s.id() == source);
            let own: Vec<_> = layer.order(CHUNKS).iter().map(|c| c.id()).collect();
            if same && own.is_empty() {
                return Ok(Outcome::from(d.edit("Set Hatch Source", |_| Ok(()))?.1));
            }
            Ok(Outcome::from(
                d.edit("Set Hatch Source", |tx| {
                    for id in own {
                        tx.remove(id)?;
                    }
                    tx.set_ref(layer_id, SOURCE, Ref::here(source))
                })?
                .1,
            ))
        },
    );
}

/// `hatch.add { at, view? }`: a hatch layer straight above the freeform (or Hex Noise) layer
/// at `at`, with it as the source, in one edit. With `view`, it goes in that view.
pub fn declare(c: &mut Commands<MapAndTerritory>) {
    declare_brush(c, "hatch.exclude", "Erase Hatch", true);
    declare_brush(c, "hatch.include", "Paint Hatch", false);
    declare_disconnect(c);
    declare_link(c);
    c.add(
        "hatch.add",
        |_| "Add Hatch Layer".into(),
        |d: &Doc, p: &Json| {
            payload::<AddArgs>(p).is_ok_and(|a| {
                d.tree().at(a.at.as_str()).is_some_and(|n| {
                    can_source(&n) && views::map_for(d.tree(), &n, a.view.as_deref()).is_some()
                })
            })
        },
        |d: &mut Doc, p: &Json| {
            let a: AddArgs = payload(p)?;
            let source = d
                .tree()
                .at(a.at.as_str())
                .filter(can_source)
                .ok_or_else(|| rhizome_pom::Error::Payload(format!("{} can't be hatched", a.at)))?;
            let map = views::map_for(d.tree(), &source, a.view.as_deref())
                .ok_or_else(|| rhizome_pom::Error::Payload("that map can't read it".into()))?;
            let source_id = source.id();
            // a coast over the source fills it, so the marks go on top of the coast
            let above =
                coast::over(&map, source_id).map_or_else(|| a.at.clone(), |l| l.path().to_string());
            let map = map.path().to_string();
            Ok(Outcome::from(
                d.edit("Add Hatch Layer", |tx| {
                    let layer = add_layer(tx, &map, &HATCH, None, Some(above))?;
                    tx.set_ref(layer, SOURCE, Ref::here(source_id))
                })?
                .1,
            ))
        },
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Pattern {
    Lines,
    Dashes,
    Stipple,
    Crosses,
}

/// How one terrain hatches. Spacing is a fraction of the hex size; the angle is in degrees.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HatchStyle {
    pub pattern: Pattern,
    pub layers: u32,
    pub angle: f64,
    pub spacing: f64,
    pub weight: f64,
    pub pen: f64,
    pub cross_size: f64,
    pub cross_aspect: f64,
    pub jitter: f64,
    pub seed: u64,
    pub tone: f64,
}

/// The notebook post's table (epic 35 story 3a), the starting look of each base type. Anything
/// not named is 1 (weight, pen, cross size and aspect) or 0 (jitter).
pub fn base_style(base: &str) -> HatchStyle {
    let style = |pattern, layers, angle, spacing, tone, jitter, seed, pen| HatchStyle {
        pattern,
        layers,
        angle,
        spacing,
        weight: 1.0,
        pen,
        cross_size: 1.0,
        cross_aspect: 1.0,
        jitter,
        seed,
        tone,
    };
    match base {
        "water" => style(Pattern::Lines, 1, 0.0, 0.17, 0.22, 0.35, 31, 0.7),
        "plains" => style(Pattern::Dashes, 1, 0.0, 0.2, 0.12, 0.5, 22, 1.0),
        "forest" => style(Pattern::Stipple, 1, 0.0, 0.15, 0.40, 0.0, 21, 1.0),
        "hills" => style(Pattern::Lines, 1, 45.0, 0.17, 0.34, 0.25, 23, 1.0),
        "mountains" => style(Pattern::Crosses, 2, 45.0, 0.28, 0.58, 0.0, 24, 1.0),
        // a base type this table doesn't know hatches as plains, so nothing is left bare
        _ => base_style("plains"),
    }
}

/// FNV-1a, 64-bit. In this crate and not `DefaultHasher`, which isn't stable across Rust
/// versions: a terrain's look must not change when the toolchain does.
pub(crate) fn fnv1a64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// A terrain's style: its base type's, with the angle turned by -15 to +15 degrees in steps of
/// 5 from a hash of its id, so two terrains of one base type tell apart. Stipple has no angle,
/// so its seed moves instead.
pub fn style_for(id: &str, base: &str) -> HatchStyle {
    let mut s = base_style(base);
    let h = fnv1a64(id);
    if s.pattern == Pattern::Stipple {
        s.seed += h % 7;
    } else {
        s.angle += ((h % 7) as f64 - 3.0) * 5.0;
    }
    s
}

/// The style key of a shape-mode Hex Noise layer's hexes (epic 35 story 12), in every palette's
/// table. A `~` starts no terrain id (they are slugs), so it can't clash with one.
pub const SHADING: &str = "~shading";

/// Engraving-style diagonal lines for shading. The hills' lines, closer and steadier; each hex's
/// own tone (`noise.rs`) replaces `tone`, which is only the style's fallback.
pub fn shading_style() -> HatchStyle {
    HatchStyle {
        pattern: Pattern::Lines,
        layers: 1,
        angle: 45.0,
        spacing: 0.12,
        weight: 1.0,
        pen: 1.0,
        cross_size: 1.0,
        cross_aspect: 1.0,
        jitter: 0.1,
        seed: 25,
        tone: 0.5,
    }
}

/// Every palette's styles: palette node id, then terrain id. The five base types and `SHADING` are keys too,
/// the base types with no offset. The key `""` holds the base types alone,
/// for a map that follows no palette node (the code fallback).
pub fn styles(tree: &Tree) -> BTreeMap<String, BTreeMap<String, HatchStyle>> {
    let mut all = palette_styles(tree);
    all.insert(String::new(), base_styles());
    all
}

fn base_styles() -> BTreeMap<String, HatchStyle> {
    BASE_TYPES
        .iter()
        .map(|b| ((*b).to_string(), base_style(b)))
        .chain([(SHADING.to_string(), shading_style())])
        .collect()
}

fn palette_styles(tree: &Tree) -> BTreeMap<String, BTreeMap<String, HatchStyle>> {
    tree.nodes()
        .into_iter()
        .filter(|n| n.type_name() == "palette")
        .map(|p| {
            let mut table = base_styles();
            for t in terrains_of(&p) {
                let style = style_for(&t.id, &t.base_type);
                table.insert(t.id, style);
            }
            (p.id().to_string(), table)
        })
        .collect()
}
