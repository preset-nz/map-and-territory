//! What a command says when the document isn't as it expects. No command path reaches these
//! today, so they are called directly.

use rhizome_core::IdSource;
use rhizome_pom::{Document, MemoryStore};

use super::commands::tidy_orders;
use super::MapAndTerritory;

#[test]
fn tidying_a_map_that_is_gone_is_an_error_not_a_panic() {
    let mut d: Document<MapAndTerritory> =
        Document::new_with_ids(MemoryStore::default(), IdSource::sequential()).unwrap();
    let said = d
        .edit("Duplicate", |tx| {
            let gone = tx.add("/campaign", "campaign", "spare")?;
            tx.remove(gone)?;
            tidy_orders(tx, gone, gone)
        })
        .err()
        .map(|e| e.to_string());
    assert_eq!(
        said.as_deref(),
        Some("the copy's map isn't in the campaign")
    );
}
