//! The list's display settings.

use super::GalleryListModel;
use crate::env::ListDisplay;

impl GalleryListModel {
    /// How the list lays out its rows, as the settings store it.
    #[must_use]
    pub fn display(&self) -> ListDisplay {
        self.lists.display()
    }

    /// Whether gallery `gallery_id` is in the download list.
    #[must_use]
    pub fn downloaded(&self, gallery_id: i64) -> bool {
        self.actions.is_downloaded(gallery_id)
    }

    /// The page the reader stopped at in gallery `gallery_id`, counted from
    /// one, once the gallery was read past its first page.
    #[must_use]
    pub fn read_progress(&self, gallery_id: i64) -> Option<i32> {
        self.actions.read_progress(gallery_id)
    }

    /// Cached download membership for `gallery_id`.
    #[must_use]
    pub fn downloaded_cached(&self, gallery_id: i64) -> bool {
        self.row_meta.is_downloaded(gallery_id)
    }

    /// Cached reading progress (1-based) for `gallery_id`.
    #[must_use]
    pub fn read_progress_cached(&self, gallery_id: i64) -> Option<i32> {
        self.row_meta.read_progress(gallery_id)
    }

    pub(super) fn refresh_row_meta(&mut self) {
        let include_reads = self.lists.display().show_progress;
        self.row_meta.refresh(
            self.actions.details().as_ref(),
            self.pages.rows().iter().map(|row| row.gallery.gallery_id),
            include_reads,
        );
    }

    /// Shows the list as a grid of thumbnails or as galleries with their
    /// details, and stores the choice.
    pub fn set_grid(&mut self, grid: bool) {
        self.lists.set_grid(grid);
        self.changes.bump();
    }
}
