//! The list's display settings and what its rows show of the host.

use super::GalleryListModel;
use crate::env::ListDisplay;
use crate::view::RowChanges;

impl GalleryListModel {
    /// How the list lays out its rows, as the settings store it.
    #[must_use]
    pub fn display(&self) -> ListDisplay {
        self.lists.display()
    }

    /// Whether the gallery of a loaded row is in the download list.
    #[must_use]
    pub fn downloaded(&self, gallery_id: i64) -> bool {
        self.pager.downloaded(gallery_id)
    }

    /// The page the reader stopped at in the gallery of a loaded row, counted
    /// from one, when progress shows and it was read past its first page.
    #[must_use]
    pub fn read_progress(&self, gallery_id: i64) -> Option<i32> {
        self.pager.read_progress(gallery_id)
    }

    /// Which rows changed.
    #[must_use]
    pub const fn row_changes(&self) -> &RowChanges {
        self.pager.pages.row_changes()
    }

    pub(super) fn refresh_row_meta(&mut self) {
        self.pager
            .refresh_meta(self.actions.details().as_ref(), self.lists.display());
    }
}
