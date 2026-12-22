//! Removing downloads from the list and their files from the disk.

use std::collections::HashSet;
use std::sync::Arc;

use ehviewer_storage::downloads;

use super::Library;
use crate::error::Error;
use crate::event::Event;
use crate::item::Item;

impl Library {
    /// Removes the downloads of `gallery_ids` from the list and the
    /// database, and reports each as removed. Galleries that are not in the
    /// list are skipped. Returns the removed downloads.
    ///
    /// # Errors
    /// The error of the database write.
    pub(crate) fn remove(&self, gallery_ids: &[i64]) -> Result<Vec<Item>, Error> {
        let removed: Vec<Item> = {
            let lists = self.lists();
            gallery_ids
                .iter()
                .filter_map(|gid| lists.get(*gid))
                .cloned()
                .collect()
        };
        let rows: Vec<_> = removed.iter().map(Item::to_row).collect();
        self.write(|database| downloads::remove_download_infos(database, &rows))?;
        {
            let gone: HashSet<i64> = removed.iter().map(Item::gid).collect();
            let mut lists = self.lists();
            lists.items.retain(|item| !gone.contains(&item.gid()));
            lists.rebuild_index();
        }
        for item in &removed {
            self.emit(&Event::Removed(Arc::new(item.clone())));
        }
        Ok(removed)
    }

    /// Deletes the download directory of `item` and forgets its name.
    ///
    /// # Errors
    /// The error of the file or database operation.
    pub fn remove_files(&self, item: &Item) -> Result<(), Error> {
        if let Some(dirname) = &item.dirname {
            self.location.remove(dirname)?;
        }
        self.write(|database| downloads::remove_dirname(database, item.gid()))
    }
}
