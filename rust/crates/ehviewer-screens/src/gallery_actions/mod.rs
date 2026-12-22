//! The gallery action sheet a long press on a gallery opens, and the
//! favorite and download questions the screens share with it.
//!
//! [`GalleryActions`] is one reusable piece that the gallery list, the
//! history, the favorites and the detail screen hold. A long press
//! ([`open`](GalleryActions::open)) offers the gallery's actions; each answer
//! is one input and the model asks the next question as a [`Sheet`]. A screen
//! with its own buttons starts a flow without the menu:
//!
//! - [`favorite`](GalleryActions::favorite) is a favorite button: it adds the
//!   gallery to the favorites or changes where it is, as the settings say or as
//!   [`Sheet::FavoriteSlot`] answers. The message says what the change did.
//! - [`remove`](GalleryActions::remove) asks to remove the gallery's download
//!   ([`Sheet::ConfirmRemove`]).
//! - [`download`](GalleryActions::download) downloads galleries.
//!
//! The outcome of each is a [`Notice`] in the [`view`](GalleryActions::view);
//! [`gallery`](GalleryActions::gallery) is the gallery a flow is about, with
//! the favorite note once it loaded. What is offered and the order of every step
//! is decided by `ehviewer_screen_rules::common_operations`; the label of a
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
mod feed;
mod view;

use std::sync::Arc;

use ehviewer_domain::InvalidInput;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::entry_actions::{NOT_FAVORITED, label_selection};
use ehviewer_domain::gallery_rules::suitable_title;
use ehviewer_screen_rules::common_operations::{Action as Step, Effect, Moving, Removal, update};

pub(crate) use feed::{apply_favorite, feed_next};
pub use view::{Choice, NOTE_LIMIT, Notice, Sheet, View};

use crate::base::Base;
use crate::env::{Details, Downloads, Failure};
use crate::gallery_detail::open_reader;
use crate::navigator::{Answer, Command, Context, Tag};
use crate::scope::Slot;

/// The tag of the notification permission request.
pub const PERMISSION_TAG: Tag = Tag::MAX;

/// The reading position that continues where the reader stopped.
const CONTINUE: i32 = -1;

enum Message {
    Started(Result<(), Failure>),
    Note(Result<String, Failure>),
    Favorite {
        adding: bool,
        /// Whether the port's answer, not `adding`, says what happened.
        direct: bool,
        result: Result<bool, Failure>,
    },
    Removed(Result<(), Failure>),
}

/// The gallery action sheet.
pub struct GalleryActions {
    details: Arc<dyn Details>,
    downloads: Arc<dyn Downloads>,
    base: Base<Message>,
    /// The note load of a screen's button; a new one supersedes it.
    notes: Slot,
    /// The favorite change of a screen's button; a new one supersedes it.
    changes: Slot,
    /// Whether the flow started at a screen's button, not at the menu.
    direct: bool,
    gallery: Option<GalleryItemSummary>,
    sheet: Option<Sheet>,
    /// Whether the favorite question has a remove row, while the note loads.
    favoring: Option<bool>,
    /// The galleries the download being asked about adds.
    downloading: Vec<GalleryItemSummary>,
    /// Whether the download waits for the notification permission's answer.
    permission: bool,
    downloads_changed: bool,
    /// The favorite note that arrived for a screen's button.
    fetched_note: Option<String>,
    notice: Option<Notice>,
}

impl GalleryActions {
    /// A sheet with nothing open.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            details: context.env.details(),
            downloads: context.env.downloads(),
            base: Base::new(context),
            notes: Slot::default(),
            changes: Slot::default(),
            direct: false,
            gallery: None,
            sheet: None,
            favoring: None,
            downloading: Vec::new(),
            permission: false,
            downloads_changed: false,
            fetched_note: None,
            notice: None,
        }
    }

    pub(crate) fn take_downloads_changed(&mut self) -> bool {
        std::mem::take(&mut self.downloads_changed)
    }

    /// The favorite note loaded for a screen's button since the last call; the
    /// screen keeps it with its gallery, so that it loads once.
    pub(crate) const fn take_fetched_note(&mut self) -> Option<String> {
        self.fetched_note.take()
    }

    /// What the sheet shows.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            sheet: self.sheet.clone(),
            notice: self.notice.clone(),
        }
    }

    pub(crate) fn details(&self) -> &Arc<dyn Details> {
        &self.details
    }

    /// The gallery the last flow is about.
    #[must_use]
    pub const fn gallery(&self) -> Option<&GalleryItemSummary> {
        self.gallery.as_ref()
    }

    /// The favorite button of a screen showing `gallery`.
    pub fn favorite(&mut self, gallery: GalleryItemSummary) {
        self.gallery = Some(gallery);
        self.direct = true;
        self.add_favorite();
        self.base.bump();
    }

    /// The download button of a screen showing the downloaded `gallery`: asks
    /// to remove the download.
    pub fn remove(&mut self, gallery: GalleryItemSummary) {
        self.gallery = Some(gallery);
        self.direct = true;
        self.ask_remove();
        self.base.bump();
    }

    /// A long press on `gallery`: offers its actions.
    pub fn open(&mut self, gallery: GalleryItemSummary) {
        let downloaded = self.details.has_download(gallery.gallery_id);
        let favorited = gallery.favorite_slot != NOT_FAVORITED;
        let mut actions = Vec::new();
        let mut sheet = None;
        for effect in update(Step::MenuOpened {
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
        self.direct = false;
        self.sheet = sheet;
        self.base.bump();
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
        for effect in update(step) {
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
        self.base.bump();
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
        for effect in update(Step::RemovalConfirmed(Removal::One)) {
            if effect == Effect::RememberRemoveFiles {
                self.details.set_remove_files(files);
            } else if effect == Effect::DeleteDownload {
                let work = self.details.remove_download(gallery_id, files);
                self.base
                    .commit(async move { Message::Removed(work.await) });
            }
        }
        self.base.bump();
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
        for effect in update(Step::LabelChosen(Moving::One { found })) {
            if effect == Effect::ChangeLabel
                && let Err(failure) = self.downloads.change_label(&[gallery_id], label.as_deref())
            {
                self.notice = Some(Notice::Failed(failure));
            }
        }
        self.base.bump();
    }

    /// The question was dismissed; nothing is said about it.
    pub fn dismiss(&mut self) {
        self.sheet = None;
        self.favoring = None;
        self.downloading.clear();
        self.base.bump();
    }

    /// Forgets the message shown.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.base.bump();
    }

    /// The end of the permission request the sheet made under
    /// [`PERMISSION_TAG`]; whether the sheet took it.
    pub fn answered(&mut self, tag: Tag, _answer: &Answer) -> bool {
        if tag != PERMISSION_TAG || !self.permission {
            return false;
        }
        self.permission = false;
        self.sort_entries();
        self.base.bump();
        true
    }

    /// Takes the results that arrived and returns what the sheet asks for.
    pub fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.base.message() {
            self.deliver(message);
            self.base.bump();
        }
        self.base.take_commands()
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
            Message::Favorite {
                adding,
                direct,
                result,
            } => match result {
                Ok(added) => self.favorite_ended(if direct { added } else { adding }, false),
                Err(_) => self.favorite_ended(adding, true),
            },
        }
    }

    /// The reader opens on the gallery the row holds, at the stored page.
    fn open_reader(&mut self) {
        if let Some(gallery) = &self.gallery {
            self.base.command(open_reader(gallery, CONTINUE));
        }
    }

    fn title(&self, gallery: &GalleryItemSummary) -> String {
        suitable_title(
            Some(&gallery.title),
            gallery.title_japanese.as_deref(),
            self.downloads.options().japanese_title,
        )
        .to_owned()
    }

    fn ask_remove(&mut self) {
        let Some(gallery) = &self.gallery else { return };
        for effect in update(Step::RemoveRequested) {
            if effect == Effect::ConfirmRemove {
                self.sheet = Some(Sheet::ConfirmRemove {
                    title: if self.direct {
                        gallery.title.clone()
                    } else {
                        self.title(gallery)
                    },
                    remove_files: self.details.remove_files(),
                });
            }
        }
    }

    fn ask_move(&mut self) {
        for effect in update(Step::MoveRequested) {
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
