//! Room 2.8.4's trigger-based invalidation tracker on a [`Writer`].
//!
//! Ported from room-runtime `TriggerBasedInvalidationTracker`,
//! `ObservedTableStates` and `ObservedTableVersions` (bytecode). Table ids are the
//! generated tracker's constructor order and names resolve case-insensitively
//! (`Locale.ROOT`); `GALLERIES_FTS` shares `GALLERIES`'s id through the shadow
//! map, so its triggers sit on `galleries`. Observing a table creates three
//! `TEMP` triggers that mark `room_table_modification_log`; every DAO write first
//! syncs triggers and, after it commits, reads and clears the marks. Room's Flow
//! queries and paging sources collect version bumps of their tables, conflated;
//! here each [`Subscription`] accumulates the names it observed that changed until
//! [`take`] drains them. The caller runs its query once when subscribing, which is
//! Room's initial emission. Like a collector ending, [`unsubscribe`] drops
//! triggers only at the next sync.

use crate::{query::Error, writer::Writer};
use ehviewer_database::schema::Database;
use rusqlite::{Connection, Transaction, TransactionBehavior};
use std::{collections::BTreeMap, fmt};

const EH_TABLES: &[&str] = &[
    "GALLERIES",
    "DOWNLOAD_LABELS",
    "DOWNLOADS",
    "DOWNLOAD_DIRNAME",
    "DOWNLOAD_ARTISTS",
    "FILTER",
    "HISTORY",
    "LOCAL_FAVORITES",
    "PROGRESS",
    "QUICK_SEARCH",
    "GALLERIES_FTS",
];
const EH_SHADOWS: &[(&str, &str)] = &[("GALLERIES_FTS", "GALLERIES")];
const SEARCH_TABLES: &[&str] = &["suggestions"];
const TRIGGERS: [&str; 3] = ["INSERT", "UPDATE", "DELETE"];
const INVALIDATED: &str = "SELECT * FROM room_table_modification_log WHERE invalidated = 1";
const RESET: &str = "UPDATE room_table_modification_log SET invalidated = 0 WHERE invalidated = 1";

/// The tables each original reactive query observes: the generated `createFlow`
/// and `LimitOffsetPagingSource` arguments (room-compiler 2.8.4 KSP).
pub mod observed {
    /// `ProgressDao.getPageFlow`.
    pub const PROGRESS_PAGE: &[&str] = &["PROGRESS"];
    /// `DownloadsDao.countByLabel`.
    pub const DOWNLOADS_BY_LABEL: &[&str] = &["DOWNLOADS", "DOWNLOAD_LABELS"];
    /// `DownloadsDao.countByArtist`.
    pub const DOWNLOADS_BY_ARTIST: &[&str] = &["DOWNLOADS", "DOWNLOAD_ARTISTS"];
    /// `LocalFavoritesDao.count`.
    pub const LOCAL_FAVORITE_COUNT: &[&str] = &["LOCAL_FAVORITES"];
    /// `HistoryDao.joinListLazy()`.
    pub const HISTORY_PAGES: &[&str] = &["HISTORY", "GALLERIES"];
    /// `HistoryDao.joinListLazy(title)`.
    pub const HISTORY_TITLE_PAGES: &[&str] = &["HISTORY", "GALLERIES", "GALLERIES_FTS"];
    /// `LocalFavoritesDao.joinListLazy()`.
    pub const LOCAL_FAVORITE_PAGES: &[&str] = &["LOCAL_FAVORITES", "GALLERIES"];
    /// `LocalFavoritesDao.joinListLazy(title)`.
    pub const LOCAL_FAVORITE_TITLE_PAGES: &[&str] =
        &["LOCAL_FAVORITES", "GALLERIES", "GALLERIES_FTS"];
}

/// One registered observer of a writer's tables.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Subscription(u64);

/// Tables of one subscription that changed since its last [`take`], in the order
/// it named them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Invalidation {
    /// The subscription notified.
    pub subscription: Subscription,
    /// The subscribed names, as given, whose tables changed.
    pub tables: Vec<String>,
}

/// Redacted subscription failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubscribeError {
    /// A name is not a table of the writer's database (Room's
    /// `IllegalArgumentException`).
    UnknownTable,
    /// Creating the triggers failed (busy, I/O); nothing was subscribed.
    Unwritable,
}

impl fmt::Display for SubscribeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnknownTable => "subscription names a table the database does not have",
            Self::Unwritable => "subscription triggers cannot be written",
        })
    }
}

impl std::error::Error for SubscribeError {}

struct Observer {
    names: Vec<String>,
    ids: Vec<usize>,
    changed: Vec<bool>,
}

/// Per-writer tracker state (`ObservedTableStates` and the observer map).
pub(crate) struct Tracker {
    tables: &'static [&'static str],
    shadows: &'static [(&'static str, &'static str)],
    /// `tablesNames`: shadow-resolved and lowercased, by id.
    tracked: Vec<String>,
    counts: Vec<u64>,
    observed: Vec<bool>,
    needs_sync: bool,
    observers: BTreeMap<u64, Observer>,
    next: u64,
}

impl Tracker {
    pub(crate) fn new(database: Database) -> Self {
        let (tables, shadows) = match database {
            Database::Eh => (EH_TABLES, EH_SHADOWS),
            Database::Search => (SEARCH_TABLES, &[][..]),
        };
        let tracked = tables
            .iter()
            .map(|name| {
                shadows
                    .iter()
                    .find(|(table, _)| table == name)
                    .map_or(*name, |(_, shadow)| shadow)
                    .to_lowercase()
            })
            .collect();
        Self {
            tables,
            shadows,
            tracked,
            counts: vec![0; tables.len()],
            observed: vec![false; tables.len()],
            needs_sync: false,
            observers: BTreeMap::new(),
            next: 0,
        }
    }

    /// `configureConnection`: skipped on a `query_only` connection.
    pub(crate) fn init(&mut self, connection: &Connection) -> rusqlite::Result<()> {
        let query_only: bool =
            connection.pragma_query_value(None, "query_only", |row| row.get(0))?;
        if query_only {
            return Ok(());
        }
        connection.execute_batch(
            "PRAGMA temp_store = MEMORY;
             PRAGMA recursive_triggers = 1;
             DROP TABLE IF EXISTS room_table_modification_log;
             CREATE TEMP TABLE IF NOT EXISTS room_table_modification_log (table_id INTEGER PRIMARY KEY, invalidated INTEGER NOT NULL DEFAULT 0)",
        )?;
        self.needs_sync = true;
        Ok(())
    }

    /// `tableIdLookup`: constructor ids, then each shadowed name takes its
    /// shadow's id.
    fn id(&self, name: &str) -> Option<usize> {
        let lower = name.to_lowercase();
        let own = |table: &str| self.tables.iter().position(|t| t.to_lowercase() == table);
        self.shadows
            .iter()
            .find(|(table, _)| table.to_lowercase() == lower)
            .and_then(|(_, shadow)| own(&shadow.to_lowercase()))
            .or_else(|| own(&lower))
    }

    /// `syncTriggers`: one `IMMEDIATE` transaction adding and dropping triggers
    /// where a table's observed state changed.
    pub(crate) fn sync(&mut self, connection: &Connection) -> Result<(), Error> {
        if !self.needs_sync {
            return Ok(());
        }
        let changes: Vec<(usize, bool)> = (0..self.tables.len())
            .filter_map(|id| {
                let wanted = self.counts[id] > 0;
                (wanted != self.observed[id]).then_some((id, wanted))
            })
            .collect();
        if !changes.is_empty() {
            let transaction =
                Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
                    .map_err(unwritable)?;
            for &(id, wanted) in &changes {
                let sql = if wanted {
                    self.start(id)
                } else {
                    self.stop(id)
                };
                transaction.execute_batch(&sql).map_err(unwritable)?;
            }
            transaction.commit().map_err(unwritable)?;
            for (id, wanted) in changes {
                self.observed[id] = wanted;
            }
        }
        self.needs_sync = false;
        Ok(())
    }

    /// `startTrackingTable`.
    fn start(&self, id: usize) -> String {
        let name = &self.tracked[id];
        let mut statements = vec![format!(
            "INSERT OR IGNORE INTO room_table_modification_log VALUES({id}, 0);"
        )];
        statements.extend(TRIGGERS.map(|kind| {
            format!(
                "CREATE TEMP TRIGGER IF NOT EXISTS `room_table_modification_trigger_{name}_{kind}` AFTER {kind} ON `{name}` BEGIN UPDATE room_table_modification_log SET invalidated = 1 WHERE table_id = {id} AND invalidated = 0; END;"
            )
        }));
        statements.concat()
    }

    /// `stopTrackingTable`; the log row stays.
    fn stop(&self, id: usize) -> String {
        let name = &self.tracked[id];
        TRIGGERS
            .map(|kind| {
                format!("DROP TRIGGER IF EXISTS `room_table_modification_trigger_{name}_{kind}`;")
            })
            .concat()
    }

    /// `checkInvalidatedTables` in an `IMMEDIATE` transaction, then the version
    /// bump each observer collects.
    pub(crate) fn refresh(&mut self, connection: &Connection) -> rusqlite::Result<()> {
        let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)?;
        let ids: Vec<i64> = transaction
            .prepare(INVALIDATED)?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if !ids.is_empty() {
            transaction.execute(RESET, [])?;
        }
        transaction.commit()?;
        for observer in self.observers.values_mut() {
            for (changed, id) in observer.changed.iter_mut().zip(&observer.ids) {
                *changed |= ids.iter().any(|&table| usize::try_from(table) == Ok(*id));
            }
        }
        Ok(())
    }
}

fn unwritable(_: rusqlite::Error) -> Error {
    Error::Unwritable
}

/// `createFlow`/`addObserver`: validate `tables` (views resolve to themselves,
/// duplicates by exact name collapse), count them, and create any missing
/// triggers now.
///
/// # Errors
///
/// [`SubscribeError::UnknownTable`] before anything changes;
/// [`SubscribeError::Unwritable`] when the triggers cannot be created.
pub fn subscribe(writer: &mut Writer, tables: &[&str]) -> Result<Subscription, SubscribeError> {
    let (tracker, connection) = writer.tracking();
    let mut names: Vec<String> = Vec::new();
    for table in tables {
        if !names.iter().any(|name| name == table) {
            names.push((*table).to_owned());
        }
    }
    let ids = names
        .iter()
        .map(|name| tracker.id(name).ok_or(SubscribeError::UnknownTable))
        .collect::<Result<Vec<_>, _>>()?;
    for &id in &ids {
        tracker.counts[id] += 1;
        if tracker.counts[id] == 1 {
            tracker.needs_sync = true;
        }
    }
    if tracker.sync(connection).is_err() {
        for &id in &ids {
            tracker.counts[id] -= 1;
        }
        return Err(SubscribeError::Unwritable);
    }
    let key = tracker.next;
    tracker.next += 1;
    let changed = vec![false; ids.len()];
    tracker.observers.insert(
        key,
        Observer {
            names,
            ids,
            changed,
        },
    );
    Ok(Subscription(key))
}

/// The collector ending: stop counting the subscription's tables; triggers no
/// one observes are dropped at the next sync. Unknown subscriptions are ignored.
pub fn unsubscribe(writer: &mut Writer, subscription: Subscription) {
    let (tracker, _) = writer.tracking();
    if let Some(observer) = tracker.observers.remove(&subscription.0) {
        for id in observer.ids {
            tracker.counts[id] -= 1;
            if tracker.counts[id] == 0 {
                tracker.needs_sync = true;
            }
        }
    }
}

/// Drain every subscription's changed tables, in subscription order.
pub fn take(writer: &mut Writer) -> Vec<Invalidation> {
    let (tracker, _) = writer.tracking();
    tracker
        .observers
        .iter_mut()
        .filter(|(_, observer)| observer.changed.contains(&true))
        .map(|(&key, observer)| Invalidation {
            subscription: Subscription(key),
            tables: observer
                .names
                .iter()
                .zip(observer.changed.iter_mut())
                .filter_map(|(name, changed)| std::mem::take(changed).then(|| name.clone()))
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests;
