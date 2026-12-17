//! The gallery action sheet a long press on a gallery opens.
//!
//! [`GalleryActions`] is one reusable piece that the gallery list and the
//! history hold. A long press ([`open`](GalleryActions::open)) offers the
//! gallery's actions; each answer is one input and the model asks the next
//! question as a [`Sheet`]. The detail screen's download button and the
//! favorites' selection hand their galleries to
//! [`download`](GalleryActions::download), which runs the same download. What is offered and the order of every step is
//! decided by `ehviewer_screen_rules::common_operations`; the label of a
//! new download and the favorite slot by `ehviewer_domain::entry_actions`.
//!
//! - **Read.** The visit is recorded, then the reader opens at once on the
//!   gallery the row holds (the reader finds its page through the history's
//!   record of the visit).
//! - **Download.** Where the platform asks for the notification permission,
//!   the sheet asks the platform first and goes on whatever the answer. The
//!   listed downloads resume; the new ones start together in the default
//!   label, in the default group, or in the label picked in
//!   [`Sheet::DownloadLabel`], which is remembered as the default or
//!   forgotten as the answer says.
//! - **Favorite.** The favorite slot is applied at once where the settings
//!   decide it, else [`Sheet::FavoriteSlot`] asks, after loading the note of a
//!   cloud favorite. The result is a [`Notice`]; a dismissed question says
//!   nothing.
//! - **Delete and move.** [`Sheet::ConfirmRemove`] remembers the state of its
//!   box; [`Sheet::MoveLabel`] moves the download unless it left the list.
//!
//! The model that holds the sheet calls [`pump`](GalleryActions::pump) from
//! its own, forwards [`answered`](GalleryActions::answered), and shows
//! [`view`](GalleryActions::view).

mod download;
mod favorite;
mod view;

use std::sync::Arc;

use ehviewer_domain::InvalidInput;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::entry_actions::label_selection;
use ehviewer_screen_rules::common_operations::{Action as Step, Effect, Moving, Removal, plan};
use ehviewer_screen_rules::gallery_transfers::suitable_title;

pub use view::{Choice, NOTE_LIMIT, Notice, Sheet, View};

use crate::env::{Details, Downloads, Failure};
use crate::gallery_detail::open_reader;
use crate::navigator::{Answer, Command, Context, Tag};
use crate::scope::{Scope, Slot};
use crate::view::Changes;

/// The tag of the notification permission request.
pub const PERMISSION_TAG: Tag = Tag::MAX;

/// The favorite slot that means no favorite.
const NOT_FAVORITED: i32 = -2;

/// The reading position that continues where the reader stopped.
const CONTINUE: i32 = -1;

enum Message {
    Started(Result<(), Failure>),
    Note(Result<String, Failure>),
    Favorite {
        adding: bool,
        result: Result<bool, Failure>,
    },
    Removed(Result<(), Failure>),
}

/// The gallery action sheet.
pub struct GalleryActions {
    details: Arc<dyn Details>,
    downloads: Arc<dyn Downloads>,
    scope: Scope<Message>,
    changes: Changes,
    commands: Vec<Command>,
    gallery: Option<GalleryItemSummary>,
    sheet: Option<Sheet>,
    /// Whether the favorite question has a remove row, while the note loads.
    favoring: Option<bool>,
    /// The galleries the download being asked about adds.
    downloading: Vec<GalleryItemSummary>,
    /// Whether the download waits for the notification permission's answer.
    permission: bool,
    downloads_changed: bool,
    notice: Option<Notice>,
}

impl GalleryActions {
    /// A sheet with nothing open.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            details: context.env.details(),
            downloads: context.env.downloads(),
            scope: Scope::new(context.env.handle()),
            changes: context.changes.clone(),
            commands: Vec::new(),
            gallery: None,
            sheet: None,
            favoring: None,
            downloading: Vec::new(),
            permission: false,
            downloads_changed: false,
            notice: None,
        }
    }

    pub(crate) fn take_downloads_changed(&mut self) -> bool {
        std::mem::take(&mut self.downloads_changed)
    }

    /// What the sheet shows.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            sheet: self.sheet.clone(),
            notice: self.notice.clone(),
        }
    }

    /// Whether gallery `gallery_id` is in the download list.
    #[must_use]
    pub fn is_downloaded(&self, gallery_id: i64) -> bool {
        self.details.has_download(gallery_id)
    }

    pub(crate) fn details(&self) -> &Arc<dyn Details> {
        &self.details
    }

    /// The page the reader stopped at in gallery `gallery_id`, counted from
    /// one, once the gallery was read past its first page.
    #[must_use]
    pub fn read_progress(&self, gallery_id: i64) -> Option<i32> {
        Some(self.details.read_page(gallery_id))
            .filter(|page| *page > 0)
            .map(|page| page + 1)
    }

    /// A long press on `gallery`: offers its actions.
    pub fn open(&mut self, gallery: GalleryItemSummary) {
        let downloaded = self.is_downloaded(gallery.gallery_id);
        let favorited = gallery.favorite_slot != NOT_FAVORITED;
        let mut actions = Vec::new();
        let mut sheet = None;
        for effect in plan(Step::MenuOpened {
            downloaded,
            favorited,
        }) {
            match effect {
                Effect::OfferRead => actions.push(Choice::Read),
                Effect::OfferDownload => actions.push(Choice::Download),
                Effect::OfferDelete => actions.push(Choice::DeleteDownload),
                Effect::OfferFavourite => actions.push(Choice::Favorite),
                Effect::OfferUnfavourite => actions.push(Choice::Unfavorite),
                Effect::OfferMove => actions.push(Choice::Move),
                // `PickAction`, the last effect: the menu is shown.
                _ => {
                    sheet = Some(Sheet::Actions {
                        title: self.title(&gallery),
                        actions: std::mem::take(&mut actions),
                    });
                }
            }
        }
        self.gallery = Some(gallery);
        self.sheet = sheet;
        self.changes.bump();
    }

    /// An action of the menu was picked.
    pub fn pick(&mut self, choice: Choice) {
        let Some(Sheet::Actions { actions, .. }) = &self.sheet else {
            return;
        };
        if !actions.contains(&choice) {
            return;
        }
        self.sheet = None;
        let step = match choice {
            Choice::Read => Step::ReadPicked,
            Choice::Download => Step::DownloadPicked,
            Choice::DeleteDownload => Step::DeletePicked,
            Choice::Favorite => Step::FavouritePicked,
            Choice::Unfavorite => Step::UnfavouritePicked,
            Choice::Move => Step::MovePicked,
        };
        for effect in plan(step) {
            if effect == Effect::RecordVisit {
                if let Some(gallery) = self.gallery.clone() {
                    self.details.record_history(gallery);
                }
            } else if effect == Effect::OpenReader {
                self.open_reader();
            } else if effect == Effect::StartDownload {
                self.download(self.gallery.clone().into_iter().collect());
            } else if effect == Effect::RemoveDownload {
                self.ask_remove();
            } else if effect == Effect::AddFavourite {
                self.add_favorite();
            } else if effect == Effect::RemoveFavourite {
                self.change_favorite(NOT_FAVORITED, "", false);
            } else if effect == Effect::MoveDownload {
                self.ask_move();
            }
        }
        self.changes.bump();
    }

    /// The removal was answered; `files` says whether the box to delete the
    /// files too was checked.
    pub fn confirm_remove(&mut self, files: bool) {
        if !matches!(self.sheet, Some(Sheet::ConfirmRemove { .. })) {
            return;
        }
        self.sheet = None;
        let Some(gallery_id) = self.gallery.as_ref().map(|gallery| gallery.gallery_id) else {
            return;
        };
        for effect in plan(Step::RemovalConfirmed(Removal::One)) {
            if effect == Effect::RememberRemoveFiles {
                self.details.set_remove_files(files);
            } else if effect == Effect::DeleteDownload {
                let work = self.details.remove_download(gallery_id, files);
                self.scope.spawn(
                    &Slot::default(),
                    async move { Message::Removed(work.await) },
                );
            }
        }
        self.changes.bump();
    }

    /// The label to move the download to: row `0` is the default group and
    /// row `n` the label at position `n - 1`.
    pub fn pick_move_label(&mut self, row: usize) {
        let Some(Sheet::MoveLabel { labels }) = &self.sheet else {
            return;
        };
        let Ok(label) = label_of(labels, row) else {
            return;
        };
        self.sheet = None;
        let Some(gallery_id) = self.gallery.as_ref().map(|gallery| gallery.gallery_id) else {
            return;
        };
        let found = self.details.download(gallery_id).is_some();
        for effect in plan(Step::LabelChosen(Moving::One { found })) {
            if effect == Effect::ChangeLabel
                && let Err(failure) = self.downloads.change_label(&[gallery_id], label.as_deref())
            {
                self.notice = Some(Notice::Failed(failure));
            }
        }
        self.changes.bump();
    }

    /// The question was dismissed; nothing is said about it.
    pub fn dismiss(&mut self) {
        self.sheet = None;
        self.favoring = None;
        self.downloading.clear();
        self.changes.bump();
    }

    /// Forgets the message shown.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.changes.bump();
    }

    /// The end of the permission request the sheet made under
    /// [`PERMISSION_TAG`]; whether the sheet took it.
    pub fn answered(&mut self, tag: Tag, _answer: &Answer) -> bool {
        if tag != PERMISSION_TAG || !self.permission {
            return false;
        }
        self.permission = false;
        self.sort_entries();
        self.changes.bump();
        true
    }

    /// Takes the results that arrived and returns what the sheet asks for.
    pub fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            self.deliver(message);
            self.changes.bump();
        }
        std::mem::take(&mut self.commands)
    }

    fn deliver(&mut self, message: Message) {
        match message {
            Message::Started(Err(failure)) | Message::Removed(Err(failure)) => {
                self.notice = Some(Notice::Failed(failure));
            }
            Message::Started(Ok(())) | Message::Removed(Ok(())) => {
                self.downloads_changed = true;
            }
            Message::Note(result) => self.note_fetched(result),
            Message::Favorite { adding, result } => self.favorite_ended(adding, result.is_err()),
        }
    }

    /// The reader opens on the gallery the row holds, at the stored page.
    fn open_reader(&mut self) {
        if let Some(gallery) = &self.gallery {
            self.commands.push(open_reader(gallery, CONTINUE));
        }
    }

    fn title(&self, gallery: &GalleryItemSummary) -> String {
        suitable_title(
            self.downloads.options().japanese_title,
            &gallery.title,
            gallery.title_japanese.as_deref(),
        )
    }

    fn ask_remove(&mut self) {
        let Some(gallery) = &self.gallery else { return };
        for effect in plan(Step::RemoveRequested) {
            if effect == Effect::ConfirmRemove {
                self.sheet = Some(Sheet::ConfirmRemove {
                    title: self.title(gallery),
                    remove_files: self.details.remove_files(),
                });
            }
        }
    }

    fn ask_move(&mut self) {
        for effect in plan(Step::MoveRequested) {
            if effect == Effect::PickLabel {
                self.sheet = Some(Sheet::MoveLabel {
                    labels: self.downloads.labels(),
                });
            }
        }
    }
}

/// The label a row of a label question names: row `0` is the default group
/// (`Some(None)`), a row beyond the labels names nothing.
fn label_of(labels: &[String], row: usize) -> Result<Option<String>, InvalidInput> {
    label_selection(row, labels.len()).map(|index| index.map(|index| labels[index].clone()))
}

#[cfg(test)]
mod download_tests;
#[cfg(test)]
mod favorite_tests;
#[cfg(test)]
mod tests;
