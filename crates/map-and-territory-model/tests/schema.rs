//! `src/test/schema.json` is the schema the model declares, as the webview gets it, so the
//! webview's tests check its kind facts against the real kinds. `just fixtures schema` writes
//! it again.

mod common;

use std::path::Path;

use map_and_territory_model::MapAndTerritory;
use rhizome_core::IdSource;
use rhizome_pom::{Document, MemoryStore};

#[test]
fn the_webview_tests_have_this_schema() {
    let doc = Document::<MapAndTerritory>::new_in(
        std::sync::Arc::new(()),
        MemoryStore::default(),
        IdSource::Ulid,
    )
    .expect("Map & Territory's model builds");
    let schema = serde_json::to_value(doc.tree().registry().schema()).unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/test/schema.json");
    if common::wanted("schema") {
        let text = serde_json::to_string_pretty(&schema).unwrap() + "\n";
        std::fs::write(&path, text).unwrap();
        return;
    }
    // compared as values: key order in an object default depends on serde_json's features
    let on_disk: serde_json::Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    assert!(
        on_disk == schema,
        "src/test/schema.json is stale: write it again with `just fixtures schema`"
    );
}
