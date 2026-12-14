//! Registered migrations reach the current version from every retained one.

use super::{Migration, Step, find, migrations, path};
use crate::{
    delegate::delegate,
    schema::{Database, schemas},
};

#[test]
fn every_retained_version_has_a_path_to_the_current_version() {
    for database in [Database::Eh, Database::Search] {
        let current = delegate(database).version;
        for schema in schemas(database) {
            let steps = path(database, schema.version, current).unwrap();
            assert_eq!(steps.len(), (current - schema.version) as usize);
            let mut version = schema.version;
            for migration in steps {
                assert_eq!(migration.from, version);
                version = migration.to;
            }
            assert_eq!(version, current);
        }
    }
}

#[test]
fn paths_follow_room_and_fail_where_room_fails() {
    assert!(path(Database::Eh, 25, 25).unwrap().is_empty());
    assert!(path(Database::Eh, 3, 25).is_none());
    assert!(path(Database::Eh, 26, 25).is_none());
    assert!(path(Database::Eh, 25, 24).is_none());
    assert!(path(Database::Search, 2, 25).is_none());
    let manual = &path(Database::Eh, 17, 18).unwrap()[0];
    assert_eq!(format!("{manual:?}"), "Migration(17 -> 18)");
    assert_eq!(manual.steps.len(), 4);
    assert_eq!(format!("{:?}", manual.steps[0]), "Step([redacted])");
    let checked: Vec<(u32, &str)> = migrations(Database::Eh)
        .iter()
        .flat_map(|migration| {
            migration.steps.iter().filter_map(move |step| match step {
                Step::ForeignKeyCheck(table) => Some((migration.from, *table)),
                Step::Sql(_) => None,
            })
        })
        .collect();
    assert_eq!(
        checked,
        [
            (13, "DOWNLOADS"),
            (13, "HISTORY"),
            (13, "LOCAL_FAVORITES"),
            (15, "DOWNLOADS"),
            (18, "DOWNLOADS"),
        ]
    );
}

#[test]
fn room_takes_the_longest_jump_that_does_not_pass_the_target() {
    // No original migration skips a version or goes down, so Room's choice
    // among several is checked on registered pairs of its own test shape.
    assert!(migrations(Database::Eh).iter().all(|m| m.to == m.from + 1));
    let registered = [
        (1, 2),
        (1, 3),
        (1, 5),
        (2, 3),
        (3, 4),
        (4, 5),
        (5, 3),
        (5, 1),
        (3, 2),
    ]
    .map(|(from, to)| Migration {
        from,
        to,
        steps: &[],
    });
    let ends = |from, to| {
        find(&registered, from, to)
            .map(|steps| steps.iter().map(|m| (m.from, m.to)).collect::<Vec<_>>())
    };
    assert_eq!(ends(1, 4), Some(vec![(1, 3), (3, 4)]));
    assert_eq!(ends(1, 5), Some(vec![(1, 5)]));
    assert_eq!(ends(2, 5), Some(vec![(2, 3), (3, 4), (4, 5)]));
    assert_eq!(ends(5, 2), Some(vec![(5, 3), (3, 2)]));
    assert_eq!(ends(5, 1), Some(vec![(5, 1)]));
    assert_eq!(ends(4, 1), None);
    assert_eq!(ends(4, 6), None);
}
