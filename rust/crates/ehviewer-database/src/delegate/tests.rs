//! The generated delegates agree with the supported schemas.

use super::{Expected, delegate};
use crate::schema::{Database, schemas};

#[test]
fn delegates_describe_the_current_supported_versions() {
    for database in [Database::Eh, Database::Search] {
        let generated = delegate(database);
        let current = schemas(database).last().unwrap();
        assert_eq!(generated.version, current.version);
        assert_eq!(generated.identity_hash, current.identity_hash);
        assert_eq!(generated.legacy_identity_hash, current.legacy_identity_hash);
        let mut created = generated.create_all_tables.to_vec();
        let mut supported = current.ddl.to_vec();
        created.sort_unstable();
        supported.sort_unstable();
        assert_eq!(created, supported);
        for table in generated.expected {
            assert!(current.entities.iter().any(|e| e.table == table.name()));
        }
        assert_eq!(generated.expected.len(), current.entities.len());
        for statement in generated.post_migrate {
            assert!(generated.create_all_tables.contains(statement));
        }
    }
}

#[test]
fn only_eh_turns_foreign_keys_on_and_validates_an_fts_table() {
    let eh = delegate(Database::Eh);
    let search = delegate(Database::Search);
    assert!(eh.foreign_keys_on_open && !search.foreign_keys_on_open);
    assert!(eh.drops_fts_sync_triggers && search.drops_fts_sync_triggers);
    assert_eq!(search.post_migrate.len(), 0);
    let fts = eh.expected.last().unwrap();
    assert!(matches!(fts, Expected::Fts(_)));
    assert_eq!(
        fts.entity(),
        "com.ehviewer.core.database.model.GalleryFtsEntity"
    );
    assert_eq!(
        eh.expected[0].entity(),
        "com.ehviewer.core.database.model.GalleryEntity"
    );
    assert_eq!(format!("{:?}", eh.expected[0]), "Expected([redacted])");
    assert_eq!(format!("{eh:?}"), "Delegate([redacted])");
}
