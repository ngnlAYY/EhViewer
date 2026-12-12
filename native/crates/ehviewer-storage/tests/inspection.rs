//! Read-only inspection against synthetic copies built from retained original DDL.

use ehviewer_database::schema::{Database, schema, schemas};
use ehviewer_storage::inspection::{Error, inspect};
use rusqlite::Connection;
use std::{
    fs,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Fresh private directory under Cargo's integration-test scratch root.
fn scratch(name: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "ehviewer-storage-{}-{}-{name}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    directory
}

/// Database file with the exact original DDL of `ddl_version`, labelled `version`.
fn copy(database: Database, ddl_version: u32, version: i64) -> PathBuf {
    let path = scratch("copy").join("copy.db");
    let connection = Connection::open(&path).unwrap();
    connection
        .pragma_update(None, "synchronous", "OFF")
        .unwrap();
    for statement in schema(database, ddl_version).unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    path
}

fn rejected(path: &Path, database: Database) -> Error {
    inspect(path, database).unwrap_err()
}

fn empty_room(version: i64, master: &str, row: Option<&str>) -> PathBuf {
    let path = scratch("room").join("room.db");
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(master).unwrap();
    if let Some(row) = row {
        connection.execute_batch(row).unwrap();
    }
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    path
}

fn sidecars(path: &Path) -> Vec<String> {
    let name = path.file_name().unwrap().to_str().unwrap().to_owned();
    let mut found: Vec<_> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|entry| *entry != name)
        .collect();
    found.sort();
    found
}

#[test]
fn every_retained_version_is_identified_exactly() {
    for database in [Database::Eh, Database::Search] {
        for expected in schemas(database) {
            let path = copy(database, expected.version, i64::from(expected.version));
            let actual = inspect(&path, database).unwrap();
            assert!(std::ptr::eq(actual, expected));
        }
    }
}

#[test]
fn inspection_never_modifies_or_creates_files() {
    let path = copy(Database::Eh, 25, 25);
    let before = fs::read(&path).unwrap();
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    assert_eq!(inspect(&path, Database::Eh).unwrap().version, 25);
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified);
    assert!(sidecars(&path).is_empty());

    let missing = scratch("missing").join("absent.db");
    assert_eq!(rejected(&missing, Database::Eh), Error::Open);
    assert!(!missing.exists());
    // No URI interpretation: a file-URI-shaped name is a literal missing path.
    let uri = PathBuf::from("file:absent.db?mode=rwc");
    assert_eq!(rejected(&uri, Database::Eh), Error::Open);
    assert!(!uri.exists());
}

#[test]
fn committed_wal_frames_are_read_without_checkpointing() {
    let path = scratch("wal").join("wal.db");
    let writer = Connection::open(&path).unwrap();
    writer.pragma_update(None, "journal_mode", "WAL").unwrap();
    writer.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    for statement in schema(Database::Eh, 25).unwrap().ddl {
        writer.execute_batch(statement).unwrap();
    }
    writer.pragma_update(None, "user_version", 25).unwrap();
    let main = fs::read(&path).unwrap();
    assert_eq!(inspect(&path, Database::Eh).unwrap().version, 25);
    assert_eq!(fs::read(&path).unwrap(), main);
    drop(writer);
    assert!(sidecars(&path).is_empty());
    // A closed WAL copy without sidecars is still readable and stays untouched.
    let closed = fs::read(&path).unwrap();
    assert_eq!(inspect(&path, Database::Eh).unwrap().version, 25);
    assert_eq!(fs::read(&path).unwrap(), closed);
    assert!(sidecars(&path).is_empty());
}

#[test]
fn literal_paths_are_escaped_and_non_utf8_paths_reject() {
    let directory = scratch("names");
    let special = directory.join("a?b#c%d e:f=g.db");
    fs::rename(copy(Database::Eh, 25, 25), &special).unwrap();
    assert_eq!(inspect(&special, Database::Eh).unwrap().version, 25);
    assert_eq!(sidecars(&special), Vec::<String>::new());
    let doubled = PathBuf::from(format!("/{}", special.display()));
    assert_eq!(inspect(&doubled, Database::Eh).unwrap().version, 25);
    let cwd = std::env::current_dir().unwrap();
    let common = cwd.ancestors().find(|a| special.starts_with(a)).unwrap();
    let mut relative = PathBuf::new();
    for _ in cwd.strip_prefix(common).unwrap().components() {
        relative.push("..");
    }
    relative.push(special.strip_prefix(common).unwrap());
    assert!(relative.is_relative());
    assert_eq!(inspect(&relative, Database::Eh).unwrap().version, 25);
    let invalid = directory.join(std::ffi::OsStr::from_bytes(b"\xff.db"));
    fs::write(&invalid, b"").unwrap();
    assert_eq!(rejected(&invalid, Database::Eh), Error::Open);
}

#[test]
fn version_selects_identity_like_room() {
    // Version 24 DDL labelled 25: identity of 24 is not the identity of 25.
    assert_eq!(
        rejected(&copy(Database::Eh, 24, 25), Database::Eh),
        Error::IdentityMismatch
    );
    // Versions 23 and 25 share one identity; the label decides, as in Room.
    let relabelled = inspect(&copy(Database::Eh, 23, 25), Database::Eh).unwrap();
    assert_eq!(relabelled.version, 25);
    // Namespaces never substitute for each other.
    assert_eq!(
        rejected(&copy(Database::Search, 2, 2), Database::Eh),
        Error::UnsupportedVersion
    );
    assert_eq!(
        rejected(&copy(Database::Eh, 25, 25), Database::Search),
        Error::UnsupportedVersion
    );
}

#[test]
fn unsupported_versions_reject_before_identity() {
    for version in [0, 3, 26, -1, i64::from(i32::MAX)] {
        assert_eq!(
            rejected(&copy(Database::Eh, 25, version), Database::Eh),
            Error::UnsupportedVersion
        );
    }
    let empty = scratch("empty").join("empty.db");
    fs::write(&empty, b"").unwrap();
    assert_eq!(rejected(&empty, Database::Eh), Error::UnsupportedVersion);
}

#[test]
fn missing_or_malformed_identity_fails_closed() {
    const MASTER: &str =
        "CREATE TABLE room_master_table (id INTEGER PRIMARY KEY,identity_hash TEXT)";
    let identity = schema(Database::Eh, 25).unwrap().identity_hash;
    assert_eq!(
        rejected(
            &empty_room(25, "CREATE TABLE other (id INTEGER)", None),
            Database::Eh
        ),
        Error::MissingIdentity
    );
    for row in [
        None,
        Some(format!(
            "INSERT INTO room_master_table VALUES (41, '{identity}')"
        )),
        Some("INSERT INTO room_master_table VALUES (42, NULL)".to_owned()),
    ] {
        assert_eq!(
            rejected(&empty_room(25, MASTER, row.as_deref()), Database::Eh),
            Error::MissingIdentity
        );
    }
    let upper = format!(
        "INSERT INTO room_master_table VALUES (42, '{}')",
        identity.to_ascii_uppercase()
    );
    // Another version's legacy hash never substitutes; TEXT affinity stores 7 as
    // '7'; an untyped column keeps a real number.
    let other = format!(
        "INSERT INTO room_master_table VALUES (42, '{}')",
        schema(Database::Eh, 24).unwrap().legacy_identity_hash
    );
    for (master, row) in [
        (MASTER, upper.as_str()),
        (MASTER, other.as_str()),
        (MASTER, "INSERT INTO room_master_table VALUES (42, 7)"),
        (
            "CREATE TABLE room_master_table (id INTEGER PRIMARY KEY,identity_hash)",
            "INSERT INTO room_master_table VALUES (42, 7.5)",
        ),
    ] {
        assert_eq!(
            rejected(&empty_room(25, master, Some(row)), Database::Eh),
            Error::IdentityMismatch
        );
    }
    // Room reads the value as text, so exact identity bytes match as TEXT or BLOB,
    // and its generated legacy identity hash is accepted too.
    let legacy = schema(Database::Eh, 25).unwrap().legacy_identity_hash;
    for row in [
        format!("INSERT INTO room_master_table VALUES (42, '{identity}')"),
        format!("INSERT INTO room_master_table VALUES (42, CAST('{identity}' AS BLOB))"),
        format!("INSERT INTO room_master_table VALUES (42, '{legacy}')"),
    ] {
        assert_eq!(
            inspect(&empty_room(25, MASTER, Some(&row)), Database::Eh)
                .unwrap()
                .version,
            25
        );
    }
    assert_eq!(
        rejected(
            &empty_room(25, "CREATE TABLE room_master_table (id INTEGER)", None),
            Database::Eh
        ),
        Error::Unreadable
    );
}

#[test]
fn unreadable_inputs_are_redacted() {
    let garbage = scratch("garbage").join("private-marker.db");
    fs::write(&garbage, [0x5a_u8; 4096]).unwrap();
    assert_eq!(rejected(&garbage, Database::Eh), Error::Unreadable);
    let directory = scratch("directory");
    assert!(inspect(&directory, Database::Eh).is_err());

    let all = [
        Error::Open,
        Error::Unreadable,
        Error::UnsupportedVersion,
        Error::MissingIdentity,
        Error::IdentityMismatch,
        Error::Engine,
    ];
    let messages: Vec<_> = all.iter().map(ToString::to_string).collect();
    for (error, message) in all.iter().zip(&messages) {
        assert!(!message.contains("private-marker"));
        assert!(!message.contains('/'));
        assert!(!format!("{error:?}").contains("private-marker"));
        let source: &dyn std::error::Error = error;
        assert!(source.source().is_none());
    }
    let mut unique = messages.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), all.len());
}
