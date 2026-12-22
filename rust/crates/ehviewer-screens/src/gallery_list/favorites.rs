//! The gallery action sheet, the account button and the favorite changes of
//! the host.

use super::{GalleryListModel, Message};
use crate::account_button;
use crate::env::{FavoriteChange, FavoriteFeed};
use crate::gallery_actions::feed_next;

impl GalleryListModel {
    /// What the account button of the list's bar shows.
    #[must_use]
    pub fn account_view(&self) -> account_button::View {
        self.account.view()
    }

    /// The row at `index` was long-pressed: the gallery action sheet opens.
    pub fn long_pressed(&mut self, index: usize) {
        if let Some(row) = self.pager.pages.rows().get(index) {
            self.actions.open(row.gallery.clone());
        }
    }

    /// The host changed a gallery's favorite status: the loaded rows follow.
    pub(super) fn favorite_changed(
        &mut self,
        feed: Box<dyn FavoriteFeed>,
        change: Option<FavoriteChange>,
    ) {
        if let Some(change) = change {
            self.pager.pages.favorite_changed(&change);
            self.base
                .spawn(&self.favorites, feed_next(feed, Message::Favorite));
        }
    }
}
