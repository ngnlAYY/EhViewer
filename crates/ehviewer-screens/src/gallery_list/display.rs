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

    /// Shows the list as a grid of thumbnails or as galleries with their
    /// details, and stores the choice.
    pub fn set_grid(&mut self, grid: bool) {
        self.lists.set_grid(grid);
        self.changes.bump();
    }
}
