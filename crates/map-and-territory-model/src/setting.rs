//! A setting of one's own (epic 30, "Editing a setting"): the lock on a built-in's copy, Make It
//! Ours, and the edits to a setting's colours and terrains. The window reads the lock, which
//! colours go together and who follows from [`facts`].

use std::collections::BTreeMap;
use std::sync::OnceLock;

use rhizome_core::{Node, Op, Ref, Tree, Value};
use rhizome_pom::{payload, Aggregate, Commands, Document, Error, Outcome};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

use super::palette::{
    catalogue, terrains_of, PaletteAggregate, PaletteState, Roles, TerrainState, REF, THEMES,
};
use super::MapAndTerritory;

type Doc = Document<MapAndTerritory>;

/// What an edit to a built-in's copy is told.
pub(crate) const LOCKED: &str = "This setting is built in. Make It Ours to edit it.";

/// The setting's colours beside its terrains, as the `palette` kind names them.
const ROLES: [&str; 8] = [
    "background",
    "gridLine",
    "primary",
    "secondary",
    "accent",
    "ink",
    "inkOnDark",
    "water",
];

/// The built-in that `node` still matches in every value it stores, name included: what makes
/// it locked. A copy from a file without the roles stores none of them and marks nothing.
pub(crate) fn built_in(node: &Node<'_>) -> Option<&'static str> {
    matching(node).map(|(name, _)| *name)
}

/// The setting as it draws: a built-in's copy takes the built-in's roles and marks.
pub(crate) fn state_of(node: &Node<'_>) -> PaletteState {
    matching(node).map_or_else(|| PaletteAggregate.get(*node), |(_, s)| s.clone())
}

/// `s` as a file from before the roles stored it.
fn before_roles(s: &PaletteState) -> PaletteState {
    let mut s = s.clone();
    (s.ink, s.ink_on_dark, s.water) = (None, None, None);
    for t in &mut s.terrains {
        t.ink_on_dark = false;
    }
    s
}

fn matching(node: &Node<'_>) -> Option<&'static (&'static str, PaletteState)> {
    static BUILT_INS: OnceLock<Vec<(&'static str, PaletteState)>> = OnceLock::new();
    if node.type_name() != "palette" {
        return None;
    }
    let state = PaletteAggregate.get(*node);
    BUILT_INS
        .get_or_init(catalogue)
        .iter()
        .find(|(_, s)| *s == state || before_roles(s) == state)
}

/// Why `at` can't be edited: it is a built-in's copy.
pub(crate) fn refusal(tree: &Tree, at: &str) -> Option<&'static str> {
    tree.at(at).and_then(|n| built_in(&n)).map(|_| LOCKED)
}

/// What the window needs about one setting.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct SettingFacts {
    /// A built-in's copy: shown, never edited.
    pub locked: bool,
    /// Its six roles, every fallback applied.
    pub roles: Roles,
    /// The terrains that take the ink on dark, by id.
    pub marked: Vec<String>,
    /// For each colour slot (`terrain:<id>`, `role:<key>`), every slot of the same colour,
    /// itself included: what a linked change takes with it.
    pub uses: BTreeMap<String, Vec<String>>,
    /// The names of the maps that draw with it, in `maps` order.
    pub maps: Vec<String>,
}

/// Two colours are one when they read as the same hex.
fn hex_of(c: [f64; 4]) -> [u8; 4] {
    c.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn slots(s: &PaletteState) -> Vec<(String, [u8; 4])> {
    let r = Roles::of(s);
    let roles = [
        s.background,
        s.grid_line,
        s.primary,
        s.secondary,
        s.accent,
        r.ink,
        r.ink_on_dark,
        r.water,
    ];
    s.terrains
        .iter()
        .map(|t| (format!("terrain:{}", t.id), hex_of(t.colour)))
        .chain(
            ROLES
                .iter()
                .zip(roles)
                .map(|(key, c)| (format!("role:{key}"), hex_of(c))),
        )
        .collect()
}

/// [`SettingFacts`] for every setting in the campaign, by node id.
pub(crate) fn facts(tree: &Tree) -> BTreeMap<String, SettingFacts> {
    let mut out = BTreeMap::new();
    let Some(themes) = tree.at(THEMES) else {
        return out;
    };
    for theme in themes.children().filter(|n| n.type_name() == "palette") {
        let state = state_of(&theme);
        let all = slots(&state);
        let uses = all
            .iter()
            .map(|(slot, colour)| {
                let same = all.iter().filter(|(_, c)| c == colour);
                (slot.clone(), same.map(|(s, _)| s.clone()).collect())
            })
            .collect();
        out.insert(
            theme.id().to_string(),
            SettingFacts {
                locked: built_in(&theme).is_some(),
                roles: Roles::of(&state),
                marked: state
                    .terrains
                    .iter()
                    .filter(|t| t.ink_on_dark)
                    .map(|t| t.id.clone())
                    .collect(),
                uses,
                maps: Vec::new(),
            },
        );
    }
    let maps = tree
        .at("/maps")
        .map(|m| m.order("maps"))
        .unwrap_or_default();
    for map in maps {
        let Some(theme) = super::palette::palette_of(tree, &map) else {
            continue;
        };
        if let (Some(f), Some(Value::Text(name))) =
            (out.get_mut(&theme.id().to_string()), map.value("name"))
        {
            f.maps.push(name);
        }
    }
    out
}

#[derive(Deserialize)]
struct MakeOursArgs {
    /// A map or the campaign: the setting it draws with is the one copied.
    at: String,
    name: String,
}

#[derive(Deserialize)]
struct ColourArgs {
    at: String,
    /// The slots to colour: one, or a [`SettingFacts::uses`] entry. A drag sends the entry it
    /// started with, so it picks nothing else up on the way past another colour.
    slots: Vec<String>,
    colour: [f64; 4],
}

#[derive(Deserialize)]
struct TerrainArgs {
    at: String,
    id: String,
    key: String,
    value: String,
}

fn refuse(message: impl Into<String>) -> Error {
    Error::Payload(message.into())
}

/// The follower the setting came from (`at` itself when it has its own, else the campaign), the
/// setting, and the name the copy takes.
fn ours(d: &Doc, a: &MakeOursArgs) -> Result<(String, PaletteState, String), String> {
    let tree = d.tree();
    let at = tree
        .at(a.at.as_str())
        .filter(|n| matches!(n.type_name(), "campaign" | "map"))
        .ok_or("only a campaign or a map follows a setting")?;
    let (follower, theme) =
        super::palette::follower_of(tree, &at).ok_or("there is no setting to copy")?;
    let follower = follower.path().to_string();
    if built_in(&theme).is_none() {
        return Err("this setting is already yours".into());
    }
    let name = a.name.trim();
    if name.is_empty() {
        return Err("give the setting a name".into());
    }
    let same = |other: &str| other.trim().to_lowercase() == name.to_lowercase();
    if catalogue().iter().any(|(n, _)| same(n)) {
        return Err(format!("{name} is a built-in's name: give it another"));
    }
    let taken = tree.at(THEMES).is_some_and(|t| {
        t.children()
            .any(|n| matches!(n.value("name"), Some(Value::Text(t)) if same(&t)))
    });
    if taken {
        return Err(format!("there is already a setting called {name}"));
    }
    // every role written out, so the copy no longer leans on a fallback
    let mut state = state_of(&theme);
    state.name = name.to_string();
    Ok((follower, state, path_name(name)))
}

/// A setting's path segment from its name: `Salt Coast` is `salt-coast`.
fn path_name(name: &str) -> String {
    let words: Vec<String> = name
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    if words.is_empty() {
        "setting".into()
    } else {
        words.join("-")
    }
}

/// The setting at `at`, when it may be edited.
fn editable<'a>(d: &'a Doc, at: &str) -> Result<Node<'a>, String> {
    let theme = d
        .tree()
        .at(at)
        .filter(|n| n.type_name() == "palette")
        .ok_or_else(|| format!("{at} isn't a setting"))?;
    match built_in(&theme) {
        Some(_) => Err(LOCKED.into()),
        None => Ok(theme),
    }
}

fn terrain_list(terrains: &[TerrainState]) -> Value {
    Value::Shaped(serde_json::to_value(terrains).expect("terrains serialise"))
}

fn set_colour(d: &mut Doc, a: ColourArgs) -> rhizome_pom::Result<Outcome> {
    let theme = editable(d, &a.at).map_err(refuse)?;
    let mut terrains = terrains_of(&theme);
    let mut roles = Vec::new();
    let mut terrains_change = false;
    for slot in &a.slots {
        if let Some(id) = slot.strip_prefix("terrain:") {
            let t = terrains.iter_mut().find(|t| t.id == id);
            t.ok_or_else(|| refuse(format!("no terrain `{id}`")))?
                .colour = a.colour;
            terrains_change = true;
        } else {
            let key = slot.strip_prefix("role:").unwrap_or(slot);
            let role = ROLES.iter().find(|r| **r == key);
            roles.push(*role.ok_or_else(|| refuse(format!("no colour `{slot}`")))?);
        }
    }
    let theme = theme.id();
    let commit = d
        .edit("Set Colour", |tx| {
            for key in roles {
                tx.set_value(theme, key, Value::Colour(a.colour))?;
            }
            if terrains_change {
                tx.set_value(theme, "terrains", terrain_list(&terrains))?;
            }
            Ok(())
        })?
        .1;
    Ok(commit.into())
}

fn set_terrain(d: &mut Doc, a: TerrainArgs) -> rhizome_pom::Result<Outcome> {
    let theme = editable(d, &a.at).map_err(refuse)?;
    let mut terrains = terrains_of(&theme);
    let t = terrains
        .iter_mut()
        .find(|t| t.id == a.id)
        .ok_or_else(|| refuse(format!("no terrain `{}`", a.id)))?;
    let label = match a.key.as_str() {
        "name" => {
            t.name = a.value;
            "Set Name"
        }
        // the shape's check refuses a type that isn't one
        "baseType" => {
            t.base_type = a.value;
            "Set Type"
        }
        "inkOnDark" => {
            t.ink_on_dark = a.value == "true";
            "Set Ink"
        }
        // the shape's check refuses one that isn't a symbol
        "symbol" => {
            t.symbol = Some(a.value).filter(|v| v != "auto");
            "Set Symbol"
        }
        "description" => {
            t.description = Some(a.value).filter(|v| !v.is_empty());
            "Set Description"
        }
        other => return Err(refuse(format!("a terrain has no `{other}` to set"))),
    };
    let theme = theme.id();
    let commit = d
        .edit(label, |tx| {
            tx.set_value(theme, "terrains", terrain_list(&terrains))
        })?
        .1;
    Ok(commit.into())
}

#[derive(Clone, Deserialize)]
struct SetArgs {
    at: String,
    key: String,
    value: Json,
}

#[derive(Deserialize)]
struct SetManyArgs {
    changes: Vec<SetArgs>,
}

/// The value's label, as POM's built-in names the undo step; its key without one.
fn value_label(d: &Doc, a: &SetArgs) -> Option<String> {
    let node = d.tree().at(a.at.as_str())?;
    let spec = node.node_type()?.values().iter().find(|s| s.key == a.key)?;
    Some(spec.label.clone().unwrap_or_else(|| a.key.clone()))
}

/// POM's `value.set` and `values.set`, with the lock in front: the built-ins can't be wrapped,
/// so they are written again over the same ops.
fn set_values(d: &mut Doc, label: String, changes: Vec<SetArgs>) -> rhizome_pom::Result<Outcome> {
    if let Some(locked) = changes.iter().find_map(|a| refusal(d.tree(), &a.at)) {
        return Err(refuse(locked));
    }
    let commit = d
        .edit(&label, |tx| {
            for a in changes {
                tx.apply(&Op::Set {
                    at: a.at,
                    key: a.key,
                    value: a.value,
                })?;
            }
            Ok(())
        })?
        .1;
    Ok(commit.into())
}

pub fn declare(c: &mut Commands<MapAndTerritory>) {
    c.add(
        "value.set",
        |_| "Set Value".into(),
        |d: &Doc, p: &Json| payload::<SetArgs>(p).is_ok_and(|a| value_label(d, &a).is_some()),
        |d: &mut Doc, p: &Json| {
            let a: SetArgs = payload(p)?;
            let label = value_label(d, &a).unwrap_or_else(|| a.key.clone());
            set_values(d, format!("Set {label}"), vec![a])
        },
    );
    c.add(
        "values.set",
        |_| "Set Values".into(),
        |d: &Doc, p: &Json| {
            payload::<SetManyArgs>(p).is_ok_and(|a| {
                !a.changes.is_empty() && a.changes.iter().all(|c| value_label(d, c).is_some())
            })
        },
        |d: &mut Doc, p: &Json| {
            let a: SetManyArgs = payload(p)?;
            let label = match a.changes.split_first() {
                Some((first, rest)) if rest.iter().all(|c| c.key == first.key) => {
                    format!("Set {}", value_label(d, first).unwrap_or_default())
                }
                _ => "Set Values".to_string(),
            };
            set_values(d, label, a.changes)
        },
    );
    c.add(
        "setting.make-ours",
        |_| "Make It Ours".into(),
        |d: &Doc, p: &Json| {
            // any name will do to ask whether there is something to copy
            payload::<MakeOursArgs>(&json!({ "at": p["at"], "name": "\u{1}" }))
                .is_ok_and(|a| ours(d, &a).is_ok())
        },
        |d: &mut Doc, p: &Json| {
            let a: MakeOursArgs = payload(p)?;
            let (follower, state, base) = ours(d, &a).map_err(refuse)?;
            let commit = d
                .edit("Make It Ours", |tx| {
                    let node = tx.add_unique(THEMES, "palette", &base)?;
                    super::palette::write(tx, node, &state)?;
                    tx.set_ref(follower.as_str(), REF, Ref::here(node))
                })?
                .1;
            Ok(commit.into())
        },
    );
    c.add(
        "setting.set-colour",
        |_| "Set Colour".into(),
        |d: &Doc, p: &Json| {
            payload::<ColourArgs>(p).is_ok_and(|a| d.tree().at(a.at.as_str()).is_some())
        },
        |d: &mut Doc, p: &Json| set_colour(d, payload(p)?),
    );
    c.add(
        "setting.set-terrain",
        |_| "Set Terrain".into(),
        |d: &Doc, p: &Json| {
            payload::<TerrainArgs>(p).is_ok_and(|a| d.tree().at(a.at.as_str()).is_some())
        },
        |d: &mut Doc, p: &Json| set_terrain(d, payload(p)?),
    );
}
