//! What the user does on the history screen.

use ehviewer_domain::screen::history::Action;
use ehviewer_domain::screen::shell::destination::Destination;

use super::{HistoryModel, INITIAL_LOAD, Message, PAGE_SIZE, PREFETCH_DISTANCE};
use crate::env::{FavoriteChange, FavoriteFeed};
use crate::navigator::Command;

impl HistoryModel {
    /// The row at `index` is shown: the next page is read when the row is
    /// within the prefetch distance of the end and none is being read.
    pub fn row_shown(&mut self, index: usize) {
        if self.refreshing || self.appending || index + PREFETCH_DISTANCE < self.rows.len() {
            return;
        }
        let Some(key) = self.next else { return };
        self.appending = true;
        let histories = std::sync::Arc::clone(&self.histories);
        let keyword = self.state.view().search;
        let total = self.total;
        self.scope.spawn(&self.slots.list, async move {
            Message::Page {
                append: true,
                result: histories.after(keyword, key, PAGE_SIZE, total).await,
            }
        });
        self.changes.bump();
    }

    /// The failed body was tapped: the list is read again.
    pub fn retry(&mut self) {
        self.refresh(INITIAL_LOAD);
        self.changes.bump();
    }

    /// A search was applied with `keyword`, which may be empty.
    pub(super) fn search_applied(&mut self, keyword: &str) {
        let effects = self.state.update(Action::SearchApplied(keyword.to_owned()));
        self.run(effects, None);
        self.changes.bump();
    }

    /// The clear button: the model asks whether to clear the history.
    pub fn clear_tapped(&mut self) {
        let effects = self.state.update(Action::ClearTapped);
        self.run(effects, None);
        self.changes.bump();
    }

    /// The answer to the question whether to clear the history.
    pub fn answer_clear(&mut self, confirmed: bool) {
        if self.dialog == Some(super::Dialog::ConfirmClear) {
            self.dialog = None;
            if confirmed {
                let effects = self.state.update(Action::ClearConfirmed);
                self.run(effects, None);
            }
            self.changes.bump();
        }
    }

    /// The row of `gallery_id` was swiped away: it leaves the history and the
    /// list is read again.
    pub fn dismissed(&mut self, gallery_id: i64) {
        let effects = self.state.update(Action::GalleryDismissed);
        self.run(effects, Some(gallery_id));
        self.changes.bump();
    }

    /// The row of `gallery_id` was long-pressed: the gallery action sheet
    /// opens.
    pub fn long_pressed(&mut self, gallery_id: i64) {
        if let Some(row) = self
            .rows
            .iter()
            .find(|row| row.gallery.gallery_id == gallery_id)
        {
            self.actions.open(row.gallery.clone());
        }
    }

    /// A row was tapped: its detail destination opens.
    pub fn open(&mut self, gallery_id: i64) {
        if let Some(row) = self
            .rows
            .iter()
            .find(|row| row.gallery.gallery_id == gallery_id)
        {
            self.commands.push(Command::Navigate {
                destination: Destination::GalleryDetail {
                    gid: gallery_id,
                    token: row.gallery.token.clone(),
                    page: 0,
                },
                single_top: false,
            });
        }
    }
}

/// Waits for the next favorite change; the feed goes on with the message.
pub(super) async fn feed_next(mut feed: Box<dyn FavoriteFeed>) -> Message {
    let change: Option<FavoriteChange> = feed.next().await;
    Message::Favorite(feed, change)
}
