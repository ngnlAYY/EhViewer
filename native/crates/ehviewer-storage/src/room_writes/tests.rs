//! Adapter results that the original schemas cannot produce on their own.

use super::{each, failure, insert_returning_id, one};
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
