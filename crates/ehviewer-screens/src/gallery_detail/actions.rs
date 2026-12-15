//! The favorite button, removing a download and the comments of the body.

use ehviewer_domain::entry_actions::{FavoriteEntry, Slot, favorite_entry, favorite_selection};
use ehviewer_domain::screen::common_operations::{Action, Effect, Placement, Removal, plan};
use ehviewer_domain::screen::shell::destination::{Links as _, url_destination};
use ehviewer_effects::request::Request as Platform;
use ehviewer_net::gallery::site_links::SiteLinks;

use super::view::{CommentsFooter, CommentsPreview, Dialog, Notice};
use super::{GalleryDetailModel, Message, ReaderRequest, Shown};
use crate::env::Failure;
use crate::navigator::{Command, Target};

/// The favorite slot that means no favorite.
const NOT_FAVORITED: i32 = -2;
/// How many comments the body previews.
const PREVIEWED: usize = 2;
/// The prefix of a link that anchors a comment.
const COMMENT_ANCHOR: &str = "#c";

impl GalleryDetailModel {
    /// The favorite button: changes the favorite status where the default
    /// slot says, or asks where to put the gallery.
    pub fn favorite(&mut self) {
        let Some(gallery) = self.summary().cloned() else {
            return;
        };
        let entry = favorite_entry(
            self.details.signed_in(),
            Slot::from_id(gallery.favorite_slot),
            Slot::from_id(self.details.default_favorite_slot()),
            gallery.favorite_note.is_none(),
        );
        let placement = match entry {
            FavoriteEntry::Decided(_) => Placement::Decided,
            FavoriteEntry::Ask { fetch_note, .. } => Placement::Ask { fetch_note },
        };
        for effect in plan(Action::FavouriteRequested(placement)) {
            match effect {
                Effect::ApplyChosen => {
                    if let FavoriteEntry::Decided(slot) = entry {
                        self.change_favorite(slot.map_or(NOT_FAVORITED, Slot::id), "");
                    }
                }
                Effect::FetchNote => {
                    if let FavoriteEntry::Ask { remove_row, .. } = entry {
                        self.favoring = Some(remove_row);
                        let work = self
                            .details
                            .favorite_note(self.gallery_id, self.token.clone());
                        self.scope
                            .spawn(&self.slots.notes, async move { Message::Note(work.await) });
                    }
                    break;
                }
                Effect::AskSlot => {
                    if let FavoriteEntry::Ask { remove_row, .. } = entry {
                        self.ask_slot(remove_row);
                    }
                    break;
                }
                _ => {}
            }
        }
        self.changes.bump();
    }

    /// The row picked in the favorite dialog, with the note typed there.
    pub fn favorite_picked(&mut self, row: usize, note: &str) {
        let Some(Dialog::FavoriteSlot { remove_row, .. }) = self.dialog else {
            return;
        };
        self.dialog = None;
        if let Ok(slot) = favorite_selection(row, remove_row) {
            self.change_favorite(slot.map_or(NOT_FAVORITED, Slot::id), note);
        }
        self.changes.bump();
    }

    fn ask_slot(&mut self, remove_row: bool) {
        self.dialog = Some(Dialog::FavoriteSlot {
            names: self.details.favorite_categories(),
            remove_row,
            note: self
                .summary()
                .and_then(|gallery| gallery.favorite_note.clone())
                .unwrap_or_default(),
        });
    }

    fn change_favorite(&mut self, slot: i32, note: &str) {
        let Some(gallery) = self.summary().cloned() else {
            return;
        };
        let work = self.details.change_favorite(gallery, slot, note.to_owned());
        self.scope.spawn(&self.slots.changes, async move {
            Message::FavoriteChanged {
                adding: slot != NOT_FAVORITED,
                result: work.await,
            }
        });
    }

    /// The note of the cloud favorite arrived.
    pub(super) fn note_fetched(&mut self, result: Result<String, Failure>) {
        match (result, self.favoring.take()) {
            (Ok(note), Some(remove_row)) => {
                if let Some(gallery) = self.summary_mut() {
                    gallery.favorite_note = Some(note);
                }
                self.ask_slot(remove_row);
            }
            (_, _) => self.favorite_ended(true, true),
        }
    }

    /// A favorite change ended: `added` says whether the gallery counts as a
    /// favorite now.
    pub(super) fn favorite_ended(&mut self, adding: bool, failed: bool) {
        for effect in plan(Action::FavouriteChanged { adding, failed }) {
            self.notice = match effect {
                Effect::SayFavourited => Some(Notice::Favorited),
                Effect::SayFavouriteFailed => Some(Notice::FavoriteFailed),
                Effect::SayUnfavourited => Some(Notice::Unfavorited),
                Effect::SayUnfavouriteFailed => Some(Notice::UnfavoriteFailed),
                _ => continue,
            };
        }
    }

    /// Asks to remove the gallery's download.
    pub(super) fn ask_remove(&mut self) {
        for effect in plan(Action::RemoveRequested) {
            if effect == Effect::ConfirmRemove {
                self.dialog = Some(Dialog::ConfirmRemoveDownload {
                    title: self
                        .summary()
                        .map(|gallery| gallery.title.clone())
                        .unwrap_or_default(),
                    remove_files: self.details.remove_files(),
                });
            }
        }
    }

    /// The removal was confirmed; `files` says whether the box to delete the
    /// files too was checked.
    pub fn confirm_remove(&mut self, files: bool) {
        if !matches!(self.dialog, Some(Dialog::ConfirmRemoveDownload { .. })) {
            return;
        }
        self.dialog = None;
        for effect in plan(Action::RemovalConfirmed(Removal::One)) {
            match effect {
                Effect::RememberRemoveFiles => self.details.set_remove_files(files),
                Effect::DeleteDownload => {
                    let work = self.details.remove_download(self.gallery_id, files);
                    self.scope.spawn(
                        &self.slots.removals,
                        async move { Message::Removed(work.await) },
                    );
                }
                _ => {}
            }
        }
        self.changes.bump();
    }

    /// The comments the body previews, when the setting shows them.
    pub(super) fn comments_preview(&self) -> Option<CommentsPreview> {
        let Shown::Detail(page) = &self.shown else {
            return None;
        };
        self.details.show_comments().then(|| CommentsPreview {
            comments: page
                .comments
                .comments
                .iter()
                .take(PREVIEWED)
                .cloned()
                .collect(),
            footer: match page.comments.comments.len() {
                0 => CommentsFooter::NoComments,
                count if count <= PREVIEWED => CommentsFooter::NoMoreComments,
                _ => CommentsFooter::MoreComments,
            },
        })
    }

    /// A comment, its author or the footer of the preview was tapped: opens
    /// the comments.
    pub fn comments_tapped(&mut self) {
        self.commands.push(Command::Navigate {
            destination: Target::GalleryComments {
                gid: self.gallery_id,
            },
            single_top: false,
        });
    }

    /// A link of a previewed comment was tapped: a comment anchor opens the
    /// comments, a page of this gallery the reader, anything else the
    /// application's screen for it or the browser.
    pub fn comment_link(&mut self, url: &str) {
        if url.starts_with(COMMENT_ANCHOR) {
            self.comments_tapped();
        } else if let (Shown::Detail(page), Some(link)) = (&self.shown, SiteLinks.page(url, true))
            && link.gid == self.gallery_id
        {
            self.readers.push(ReaderRequest {
                gallery: page.detail.gallery_info.clone(),
                page: link.page_index,
            });
        } else if let Some(destination) = url_destination(&SiteLinks, url) {
            self.commands.push(Command::Navigate {
                destination,
                single_top: false,
            });
        } else {
            self.commands.push(Command::Platform {
                request: Platform::OpenUrl(url.to_owned()),
                tag: self.next_tag,
            });
            self.next_tag += 1;
        }
        self.changes.bump();
    }
}
