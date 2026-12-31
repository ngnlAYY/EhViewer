//! Removing downloads from the list and their files from the disk.

use std::collections::HashSet;
use std::sync::Arc;

use ehviewer_storage::downloads;

use super::Library;
use crate::error::Error;
use crate::event::Event;
use crate::item::Item;
use ehviewer_locks::Locked;

impl Library {
    /// Removes the downloads of `gallery_ids` from the list and the
    /// database, and reports each as removed. Galleries that are not in the
    /// list are skipped. Returns the removed downloads.
    ///
    /// # Errors
    /// The error of the database write.
    pub(crate) fn remove(&self, gallery_ids: &[i64]) -> Result<Vec<Item>, Error> {
        let removed = {
            // The lists stay locked over the write, so no other change lists or
            // stores one of these downloads in between.
            let mut lists = self.lists();
            let removed: Vec<Item> = gallery_ids
                .iter()
                .filter_map(|gid| lists.get(*gid))
                .cloned()
                .collect();
            let rows: Vec<_> = removed.iter().map(Item::to_row).collect();
            self.write(|database| downloads::remove_download_infos(database, &rows))?;
            let gone: HashSet<i64> = removed.iter().map(Item::gid).collect();
            lists.items.retain(|item| !gone.contains(&item.gid()));
            lists.rebuild_index();
            removed
        };
        for item in &removed {
            self.emit(&Event::Removed(Arc::new(item.clone())));
        }
        Ok(removed)
    }

    /// Whether the download directory of the gallery is being removed.
    pub(super) fn removing_files(&self, gallery_id: i64) -> bool {
        self.removals.locked().contains(&gallery_id)
    }

    /// Deletes the download directory of `item` and forgets its name. The queen
    /// that serves the gallery, if there is one, lets go of the directory first,
    /// and until the call ends a lookup that does not create the directory finds
    /// none.
    ///
    /// # Errors
    /// The error of the file or database operation.
    pub(crate) fn remove_files(&self, item: &Item) -> Result<(), Error> {
        let _removal = Removal::mark(self, item.gid());
        if let Some(dirname) = &item.dirname {
            if let Some(removing) = self.removing.get() {
                removing(item.gid());
            }
            self.location.remove(dirname)?;
        }
        self.write(|database| downloads::remove_dirname(database, item.gid()))
    }
}

/// Marks one removal of a gallery's directory until it is dropped.
struct Removal<'a> {
    library: &'a Library,
    gallery_id: i64,
}

impl<'a> Removal<'a> {
    fn mark(library: &'a Library, gallery_id: i64) -> Self {
        library.removals.locked().push(gallery_id);
        Self {
            library,
            gallery_id,
        }
    }
}

impl Drop for Removal<'_> {
    fn drop(&mut self) {
        let mut removals = self.library.removals.locked();
        if let Some(at) = removals.iter().position(|gid| *gid == self.gallery_id) {
            removals.swap_remove(at);
        }
    }
}
