//! Map & Territory's object model on POM: the campaign tree, its kinds and policy, and
//! the commands that edit it. Design: `guidance/projects/map-and-territory/design/object-model.md`.
//!
//! Headless on purpose: this crate never depends on Tauri, so a CLI or Python module can
//! link it. The app's document host (`src-tauri/src/document.rs`) carries it to the
//! webview. `Context = ()`: M&T has no sidecar. Nothing in Rust draws; `Projection` is
//! [`Derived`], the values the window reads from the mirror instead of working out again.

mod booklet;
mod cliffs;
mod coast;
mod commands;
mod compass;
pub mod coords;
mod derived;
pub mod field;
mod freeform;
mod hatch;
pub mod icon;
mod kinds;
pub mod locations;
mod noise;
mod outline;
mod palette;
pub mod print;
mod setting;
mod settings_2025;
mod terrain;
pub mod texture;
pub mod views;
mod voxels;

pub use derived::Derived;

#[cfg(test)]
mod booklet_tests;
#[cfg(test)]
mod coast_tests;
#[cfg(test)]
mod commands_tests;
#[cfg(test)]
mod compass_tests;
#[cfg(test)]
mod coords_tests;
#[cfg(test)]
mod derived_tests;
#[cfg(test)]
mod field_tests;
#[cfg(test)]
mod freeform_tests;
#[cfg(test)]
mod furniture_tests;
#[cfg(test)]
mod hatch_tests;
#[cfg(test)]
mod icon_tests;
#[cfg(test)]
mod layer_tests;
#[cfg(test)]
mod locations_tests;
mod marks;
#[cfg(test)]
mod noise_tests;
#[cfg(test)]
mod outline_tests;
#[cfg(test)]
mod palette_tests;
#[cfg(test)]
mod print_tests;
#[cfg(test)]
mod setting_tests;
#[cfg(test)]
mod terrain_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod texture_tests;
#[cfg(test)]
mod views_tests;

use rhizome_core::{Changeset, Edit, Tree, Value};
use rhizome_pom::{Commands, Kinds, ObjectModel};

/// The extension of a campaign file.
pub const EXTENSION: &str = "campaign";
/// The campaign node, which [`MapAndTerritory::seed`] puts in every document.
pub const CAMPAIGN: &str = "/campaign/campaign";

pub struct MapAndTerritory;

impl ObjectModel for MapAndTerritory {
    const NAME: &'static str = "Map & Territory";
    const EXTENSION: &'static str = EXTENSION;
    type Projection = Derived;
    type Context = ();

    fn kinds(k: &mut Kinds, _: &()) {
        kinds::declare(k);
    }

    /// Every new document holds the campaign node, which carries the campaign's own values
    /// (rhizome refuses `add` under `/`, so they can't live on a category).
    fn seed(tx: &mut Edit<'_>, _: &()) -> rhizome_core::Result<()> {
        let campaign = tx.add("/campaign", "campaign", "campaign")?;
        tx.set_value(campaign, "name", Value::Text("Untitled Campaign".into()))?;
        palette::seed(tx, campaign)
    }

    fn project(tree: &Tree, into: &mut Derived, _: Option<&Changeset>) {
        // the noise layers whose inputs held keep the hexes they had
        *into = Derived::reusing(tree, std::mem::take(into));
    }

    fn mirrored(derived: &Derived) -> Option<serde_json::Value> {
        serde_json::to_value(derived).ok()
    }

    fn commands(c: &mut Commands<Self>) {
        booklet::declare(c);
        coast::declare(c);
        commands::declare(c);
        compass::declare(c);
        hatch::declare(c);
        locations::declare(c);
        palette::declare(c);
        // after the built-ins: its value.set and values.set replace POM's
        setting::declare(c);
    }
}
