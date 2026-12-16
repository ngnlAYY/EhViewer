//! The gallery action sheet, the account button and the favorite changes of
//! the host.

use super::{GalleryListModel, Message};
use crate::account_button::AccountButton;
use crate::env::{FavoriteChange, FavoriteFeed};
use crate::gallery_actions::GalleryActions;

/// Waits for the next favorite change; the feed goes on with the message.
pub(super) async fn next(mut feed: Box<dyn FavoriteFeed>) -> Message {
    let change = feed.next().await;
    Message::Favorite(feed, change)
}

impl GalleryListModel {
    /// The account button of the list's bar.
    #[must_use]
    pub const fn account(&self) -> &AccountButton {
        &self.account
    }

    /// The account button of the list's bar, for its inputs.
    pub const fn account_mut(&mut self) -> &mut AccountButton {
        &mut self.account
    }

    /// The gallery action sheet a long press opens.
    pub fn actions_mut(&mut self) -> &mut GalleryActions {
        &mut self.actions
    }

    /// The row at `index` was long-pressed: the gallery action sheet opens.
    pub fn long_pressed(&mut self, index: usize) {
        if let Some(row) = self.pages.rows().get(index) {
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
            self.pages.favorite_changed(&change);
            self.scope.spawn(&self.favorites, next(feed));
        }
    }
}
