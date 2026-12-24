//! What the gallery detail screen keeps across a restart.

use ehviewer_domain::contracts::GalleryItemSummary;

use super::GalleryDetailModel;
use crate::env::Failure;
use crate::navigator::Saved;

/// The failure and the row `saved` holds for the gallery `gallery_id` with
/// page token `token`; a row of another gallery or token is left out.
pub(super) fn kept(
    saved: Option<&Saved>,
    gallery_id: i64,
    token: &str,
) -> (Option<Failure>, Option<Box<GalleryItemSummary>>) {
    let Some(Saved::GalleryDetail { error, row }) = saved else {
        return (None, None);
    };
    let row = row
        .clone()
        .filter(|row| row.gallery_id == gallery_id && row.token == token);
    (error.clone(), row)
}

impl GalleryDetailModel {
    /// The failure, and on a screen a row opened the gallery as it shows now.
    pub(super) fn keep(&self) -> Saved {
        let row = self.summary().filter(|_| self.from_row);
        Saved::GalleryDetail {
            error: self.error.clone(),
            row: row.cloned().map(Box::new),
        }
    }
}
