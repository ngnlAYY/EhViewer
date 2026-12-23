//! The download list and the download labels, in memory and in the database.
//!
//! A [`Library`] holds every download and label the user sees. Its operations
//! write the database first and change the lists afterwards, so a failed write
//! leaves both as they were. It implements the spider's [`ehviewer_spider::Downloads`] over the
//! download [`Location`]: the directory of a gallery is named `<gid>-<title>`
//! (made safe for FAT) when it is first needed and the name is stored.
//!
//! - `backup`: exporting the database and importing a backup copy.
//! - `import`: importing existing download directories under the location.
//! - `labels`: adding, renaming, deleting, moving and assigning labels.
//! - `ordering`: sorting, inserting and filtering the list.
//! - `metadata`: filling missing pages, tags and artists from the files of the
//!   download directories.
//! - `removal`: removing downloads and their files.

mod backup;
mod import;
mod labels;
mod metadata;
mod ordering;
mod records;
mod removal;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use ehviewer_domain::download::DownloadState;
use ehviewer_domain::download_startup::normalize_state;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_storage::downloads::{self, Artist, Download, DownloadInfo};
use ehviewer_storage::library::Gallery;
use ehviewer_storage::lists::{self, DownloadLabel};
use ehviewer_storage::writer::Writer;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::error::Error;
use crate::event::{Event, Events};
use crate::item::Item;
use crate::location::Location;
use crate::settings::Settings;
use ehviewer_locks::Locked;

/// The stored rows of the artists of gallery `gid`.
fn artist_rows(gid: i64, artists: &[String]) -> Vec<Artist> {
    artists
        .iter()
        .map(|artist| Artist {
            gid,
            artist: artist.clone(),
        })
        .collect()
}

/// The lists a library keeps in memory.
pub(crate) struct Lists {
    /// Every download, in display order.
    pub(crate) items: Vec<Item>,
    /// Maps each download's gallery id to its slot in `items`.
    index: HashMap<i64, usize>,
    /// Every label, in position order.
    pub(crate) labels: Vec<DownloadLabel>,
}

impl Lists {
    fn new(items: Vec<Item>, labels: Vec<DownloadLabel>) -> Self {
        let mut lists = Self {
            items,
            index: HashMap::new(),
            labels,
        };
        lists.rebuild_index();
        lists
    }

    pub(crate) fn rebuild_index(&mut self) {
        self.index.clear();
        self.index.reserve(self.items.len());
        for (at, item) in self.items.iter().enumerate() {
            self.index.insert(item.gid(), at);
        }
    }

    pub(crate) fn get(&self, gid: i64) -> Option<&Item> {
        self.index.get(&gid).and_then(|&at| self.items.get(at))
    }

    pub(crate) fn get_mut(&mut self, gid: i64) -> Option<&mut Item> {
        self.index
            .get(&gid)
            .copied()
            .and_then(|at| self.items.get_mut(at))
    }

    pub(crate) fn contains(&self, gid: i64) -> bool {
        self.index.contains_key(&gid)
    }

    /// Adds `item` at the end.
    pub(crate) fn push(&mut self, item: Item) {
        self.index.insert(item.gid(), self.items.len());
        self.items.push(item);
    }
}

/// The download list and labels.
pub struct Library {
    database: Mutex<Writer>,
    location: Arc<dyn Location>,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    preferences: SharedPreferences,
    lists: Mutex<Lists>,
    events: Events,
}

impl Library {
    /// Loads the downloads and labels of the database behind `database`.
    ///
    /// Waiting and downloading states do not survive a restart: they become
    /// "none" in the list and in the database. `clock` gives the time in
    /// milliseconds since the Unix epoch, which stamps new downloads.
    ///
    /// # Errors
    /// The error of the database read or write.
    pub fn open(
        mut database: Writer,
        location: Arc<dyn Location>,
        preferences: SharedPreferences,
        clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    ) -> Result<Arc<Self>, Error> {
        let mut rows = downloads::download_infos(&database)?;
        let labels = lists::download_labels(&database)?;
        let mut restored = Vec::new();
        for row in &mut rows {
            let state = normalize_state(row.download.state);
            if state != row.download.state {
                row.download.state = state;
                restored.push(row.download.clone());
            }
        }
        if !restored.is_empty() {
            downloads::update_downloads(&mut database, &restored)?;
        }
        Ok(Arc::new(Self {
            database: Mutex::new(database),
            location,
            clock,
            preferences,
            lists: Mutex::new(Lists::new(
                rows.into_iter().map(Item::from_row).collect(),
                labels,
            )),
            events: Events::default(),
        }))
    }

    /// The download location.
    #[must_use]
    pub fn location(&self) -> &Arc<dyn Location> {
        &self.location
    }

    /// The download settings.
    ///
    /// # Errors
    /// The error of reading the settings file or of a stored value.
    pub fn settings(&self) -> Result<Settings, Error> {
        self.preferences.with(Settings::from_preferences)?
    }

    #[cfg(test)]
    pub(crate) fn preferences_mut(
        &self,
        edit: impl FnOnce(&mut ehviewer_preferences::preferences::Preferences),
    ) {
        self.preferences.change(edit).unwrap();
    }

    /// A channel of the events from now on; it ends when the receiver is
    /// dropped.
    #[must_use]
    pub fn subscribe(&self) -> UnboundedReceiver<Event> {
        self.events.subscribe()
    }

    /// Every download, in display order.
    #[must_use]
    pub fn items(&self) -> Vec<Item> {
        self.lists.locked().items.clone()
    }

    /// The download of a gallery.
    #[must_use]
    pub fn item(&self, gallery_id: i64) -> Option<Item> {
        self.lists.locked().get(gallery_id).cloned()
    }

    /// Reads the download of gallery `gallery_id` in place, without cloning
    /// its [`Item`]; `None` when the gallery has none. `read` runs under the
    /// list's lock and must not call back into the library.
    pub fn with_item<R>(&self, gallery_id: i64, read: impl FnOnce(&Item) -> R) -> Option<R> {
        self.lists.locked().get(gallery_id).map(read)
    }

    /// Whether the gallery is in the list.
    #[must_use]
    pub fn contains(&self, gallery_id: i64) -> bool {
        self.lists.locked().contains(gallery_id)
    }

    /// Whether the gallery has a non-invalid entry in the download list, without cloning its [`Item`].
    #[must_use]
    pub fn has_download(&self, gallery_id: i64) -> bool {
        self.state(gallery_id) != DownloadState::Invalid
    }

    /// The subset of `gallery_ids` currently in the download list with a non-invalid state.
    #[must_use]
    pub fn has_downloads(&self, gallery_ids: &[i64]) -> HashSet<i64> {
        let lists = self.lists.locked();
        gallery_ids
            .iter()
            .copied()
            .filter(|gid| {
                lists
                    .get(*gid)
                    .is_some_and(|item| item.state != DownloadState::Invalid)
            })
            .collect()
    }

    /// The state of a download; a gallery that is not in the list is
    /// [`DownloadState::Invalid`].
    #[must_use]
    pub fn state(&self, gallery_id: i64) -> DownloadState {
        self.lists
            .locked()
            .get(gallery_id)
            .map_or(DownloadState::Invalid, |item| item.state)
    }

    /// Clears the reading progress of every gallery.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn reset_all_reading_progress(&self) -> Result<(), Error> {
        self.write(ehviewer_storage::library::clear_progress)
    }

    /// The download directory of `item`, when it exists.
    pub(crate) fn directory_of(
        &self,
        item: &Item,
    ) -> std::io::Result<Option<Arc<dyn ehviewer_spider::Directory>>> {
        match &item.dirname {
            Some(dirname) => self.location.directory(dirname, false),
            None => Ok(None),
        }
    }

    pub(crate) fn lists(&self) -> std::sync::MutexGuard<'_, Lists> {
        self.lists.locked()
    }

    pub(crate) fn emit(&self, event: &Event) {
        self.events.emit(event);
    }

    pub(crate) fn now_millis(&self) -> i64 {
        (self.clock)()
    }

    /// One database operation.
    pub(crate) fn write<T>(
        &self,
        operation: impl FnOnce(&mut Writer) -> Result<T, ehviewer_storage::query::Error>,
    ) -> Result<T, Error> {
        Ok(operation(&mut self.database.locked())?)
    }

    /// Stores `pages` as the page count of download `gallery_id` when it is
    /// usable and differs from the stored count, then reports the download
    /// changed.
    pub(crate) fn update_pages(&self, gallery_id: i64, pages: i32) -> Result<bool, Error> {
        if pages <= 0 {
            return Ok(false);
        }
        // The lists stay locked over the write, so no other change of the
        // download falls between the copy and the row.
        let mut lists = self.lists();
        let Some(stored) = lists.get_mut(gallery_id) else {
            return Ok(false);
        };
        if pages == stored.gallery.pages {
            return Ok(false);
        }
        let mut item = stored.clone();
        item.gallery.pages = pages;
        self.persist(&item)?;
        stored.gallery.pages = pages;
        drop(lists);
        self.emit(&Event::Changed(item.into()));
        Ok(true)
    }

    /// Records a visit to the gallery of `item` in the history, now.
    pub(crate) fn record_history(&self, item: &Item) -> Result<(), Error> {
        let now = self.now_millis();
        self.write(|database| ehviewer_storage::library::put_history(database, &item.gallery, now))
    }

    /// Stores the gallery and the download row of `item`, adding them when
    /// they are not stored. Like every write of the list, it leaves the
    /// favorite slot of a stored gallery to the favorites.
    pub(crate) fn persist(&self, item: &Item) -> Result<(), Error> {
        self.write(|database| {
            downloads::put_download_info_keeping_favorite(database, &item.to_row())
        })
    }

    /// [`Library::persist`] of the listed download of `gallery_id`, if any.
    pub(crate) fn persist_listed(&self, gallery_id: i64) -> Result<(), Error> {
        let lists = self.lists();
        lists
            .get(gallery_id)
            .map_or(Ok(()), |item| self.persist(item))
    }

    /// Updates the stored gallery and download rows of the downloads of
    /// `items`, one transaction for the galleries and one for the downloads.
    /// Rows that are not stored are not added.
    ///
    /// The rows are those of the list as it is now, not of the copies given:
    /// a label may have changed since they were taken.
    pub(crate) fn persist_states(&self, items: &[Arc<Item>]) -> Result<(), Error> {
        let lists = self.lists();
        let items: Vec<&Item> = items
            .iter()
            .filter_map(|item| lists.get(item.gid()))
            .collect();
        let galleries: Vec<Gallery> = items.iter().map(|item| item.gallery.clone()).collect();
        let rows: Vec<Download> = items.iter().map(|item| item.download_row()).collect();
        self.write(|database| {
            ehviewer_storage::library::update_galleries_keeping_favorite(database, &galleries)?;
            downloads::update_downloads(database, &rows)
        })
    }

    /// Adds the downloads and labels a backup import stored.
    ///
    /// # Errors
    /// The error of reading the settings.
    pub fn adopt_imported(
        &self,
        labels: Vec<DownloadLabel>,
        imported: Vec<DownloadInfo>,
    ) -> Result<(), Error> {
        let settings = self.settings()?;
        let mut lists = self.lists.locked();
        lists.labels.extend(labels);
        if !imported.is_empty() {
            lists.items.extend(imported.into_iter().map(Item::from_row));
            ordering::arrange(&mut lists.items, settings);
            lists.rebuild_index();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
