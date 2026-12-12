//! Adapter results that the original schemas cannot produce on their own.

use super::{each, failure, insert_returning_id, one, upsert};
use crate::query::Error;
use rusqlite::Connection;

#[test]
fn ignored_inserts_answer_minus_one_like_insert_and_return_id() {
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch(
            "CREATE TABLE t (id INTEGER PRIMARY KEY, v INTEGER);
             CREATE TRIGGER skip BEFORE INSERT ON t WHEN NEW.v < 0
             BEGIN SELECT RAISE(IGNORE); END;",
        )
        .unwrap();
    let insert = "INSERT OR ABORT INTO t (id, v) VALUES (?, ?)";
    assert_eq!(insert_returning_id(&connection, insert, (7, 1)), Ok(7));
    assert_eq!(insert_returning_id(&connection, insert, (8, -1)), Ok(-1));
    assert_eq!(
        insert_returning_id(&connection, insert, (7, 1)),
        Err(Error::Constraint)
    );
    assert_eq!(
        one(&connection, "INSERT INTO missing VALUES (?)", [1]),
        Err(Error::Unwritable)
    );
    assert_eq!(
        each(&connection, insert, [(9, 1), (7, 1)]),
        Err(Error::Constraint)
    );
    // Without a transaction the first row stays: rollback belongs to the writer.
    let count: i64 = connection
        .query_row("SELECT COUNT(*) FROM t", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 2);
    assert_eq!(failure(rusqlite::Error::InvalidQuery), Error::Unwritable);
}

#[test]
fn upsert_updates_only_after_failures_room_reads_as_uniqueness() {
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE parent (id INTEGER PRIMARY KEY);
             INSERT INTO parent VALUES (1);
             CREATE TABLE t (
                 id INTEGER PRIMARY KEY,
                 name TEXT NOT NULL UNIQUE,
                 v INTEGER CONSTRAINT unique_looking CHECK (v >= 0),
                 parent INTEGER REFERENCES parent(id)
             );",
        )
        .unwrap();
    let insert = "INSERT INTO t (id, name, v, parent) VALUES (?, ?, ?, ?)";
    let update = "UPDATE t SET name = ?, v = 100 WHERE id = ?";
    let row = |connection: &Connection, id: i64| -> (String, i64) {
        connection
            .query_row("SELECT name, v FROM t WHERE id = ?", [id], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap()
    };
    let run = |id: i64, name: &str, v: i64, parent: Option<i64>| {
        upsert(
            &connection,
            (insert, (id, name, v, parent)),
            (update, (name, id)),
        )
    };
    assert_eq!(run(1, "a", 1, Some(1)), Ok(()));
    // SQLITE_CONSTRAINT_PRIMARYKEY (1555): update.
    assert_eq!(run(1, "b", 2, Some(1)), Ok(()));
    assert_eq!(row(&connection, 1), ("b".to_owned(), 100));
    // SQLITE_CONSTRAINT_UNIQUE (2067) on another column: Room's update matches id 2,
    // which does not exist, so nothing changes.
    assert_eq!(run(2, "b", 3, None), Ok(()));
    assert_eq!(row(&connection, 1), ("b".to_owned(), 100));
    // A CHECK constraint whose name contains "unique" is read as uniqueness too.
    assert_eq!(run(1, "c", -1, None), Ok(()));
    assert_eq!(row(&connection, 1), ("c".to_owned(), 100));
    // Foreign key and other constraint failures are rethrown.
    assert_eq!(run(3, "d", 1, Some(9)), Err(Error::Constraint));
    assert_eq!(
        upsert(
            &connection,
            ("INSERT INTO t (id, name) VALUES (?, NULL)", [4]),
            (update, ("e", 4))
        ),
        Err(Error::Constraint)
    );
    // Anything that is not an SQLite failure is not uniqueness either.
    assert_eq!(
        upsert(&connection, (insert, [5]), (update, ("e", 5))),
        Err(Error::Unwritable)
    );
}
