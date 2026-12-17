//! The surface of the gallery detail screen.

mod convert;
mod dialogs;
mod records;

use std::sync::Arc;

use ehviewer_domain::contracts::GalleryTagVote;
use ehviewer_domain::gallery_actions::{Direction, TagAction as Action, tag_menu};
use ehviewer_i18n::{Catalog, Str};
use ehviewer_screens::gallery_detail::GalleryDetailModel;

use super::Shell;
use super::access::Access;
use super::images::PreviewKey;

#[cfg(test)]
mod convert_tests;
#[cfg(test)]
mod dialog_tests;
#[cfg(test)]
pub(super) mod tests;

pub use records::{
    ArchiveItem, CommentsPreview, DetailBody, DetailContent, DetailDialog, DetailLabels,
    DetailPage, DetailSnapshot, DetailState, DetailTag, DetailTagGroup, FundsItem, InfoAction,
    InfoCard, InfoRow, PreviewCell, PreviewState, ReadOffer, TagAction, TagMenuRow, TorrentRow,
};

/// The handle of the entry of a gallery's detail screen.
#[derive(uniffi::Object)]
pub struct GalleryDetailScreen {
    access: Access,
}

impl GalleryDetailScreen {
    pub(super) const fn new(access: Access) -> Self {
        Self { access }
    }

    fn write<R>(&self, input: impl FnOnce(&mut GalleryDetailModel) -> R) -> Option<R> {
        self.access.write(input)
    }

    /// The vote the account cast on `tag`, `namespace:text`.
    fn vote_on(model: &GalleryDetailModel, tag: &str) -> Option<Direction> {
        let (namespace, text) = tag.split_once(':')?;
        let page = model.view();
        let ehviewer_screens::gallery_detail::Body::Content(content) = page.body else {
            return None;
        };
        let ehviewer_screens::gallery_detail::Detail::Loaded(loaded) = content.detail else {
            return None;
        };
        loaded
            .tags
            .iter()
            .filter(|group| group.namespace == namespace)
            .flat_map(|group| &group.tags)
            .find(|candidate| candidate.text == text)
            .and_then(|found| match found.vote {
                GalleryTagVote::None => None,
                GalleryTagVote::Up => Some(Direction::Up),
                GalleryTagVote::Down => Some(Direction::Down),
            })
    }
}

impl Shell {
    pub(super) fn detail_handle(&self, entry: u64) -> Arc<GalleryDetailScreen> {
        Arc::new(GalleryDetailScreen::new(self.access(entry)))
    }
}

fn widen(index: u32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

#[uniffi::export]
impl GalleryDetailScreen {
    /// The screen as it is now; `None` once the entry left the stack.
    #[must_use]
    pub fn snapshot(&self) -> Option<DetailSnapshot> {
        let catalog = self.access.catalog();
        let clock = self.access.clock();
        self.access
            .read(|model: &GalleryDetailModel| convert::snapshot(model, catalog, clock.as_ref()))
    }

    /// The previews to load into the caches while the preview at `index`
    /// shows.
    #[must_use]
    pub fn prefetch(&self, index: u32) -> Vec<PreviewKey> {
        let index = widen(index);
        self.access
            .read(|model: &GalleryDetailModel| {
                model.prefetch(index).iter().map(PreviewKey::of).collect()
            })
            .unwrap_or_default()
    }

    /// The preview at `position` shows: loads the preview pages it needs.
    pub fn preview_shown(&self, position: i32) {
        self.write(|model| model.preview_shown(position));
    }

    /// Loads the previews again after a failure.
    pub fn retry_previews(&self) {
        self.write(GalleryDetailModel::retry_previews);
    }

    /// The preview at `position` was tapped: opens the reader there.
    pub fn open_preview(&self, position: i32) {
        self.write(|model| model.open_page(position));
    }

    /// The share button.
    pub fn share(&self) {
        self.write(GalleryDetailModel::share);
    }

    /// The add tag button.
    pub fn add_tag(&self) {
        self.write(GalleryDetailModel::add_tag);
    }

    /// The add tag dialog's answer.
    #[allow(
        clippy::needless_pass_by_value,
        reason = "the binding hands the list over by value"
    )]
    pub fn tags_chosen(&self, tags: Vec<String>) {
        self.write(|model| model.tags_chosen(&tags));
    }

    /// The refresh button.
    pub fn refresh(&self) {
        self.write(GalleryDetailModel::refresh);
    }

    /// The clear image cache button.
    pub fn clear_cache(&self) {
        self.write(GalleryDetailModel::clear_cache);
    }

    /// The open with other app button.
    pub fn open_browser(&self) {
        self.write(GalleryDetailModel::open_browser);
    }

    /// The export as archive button.
    pub fn export_archive(&self) {
        self.write(GalleryDetailModel::export);
    }

    /// The error was tapped.
    pub fn retry(&self) {
        self.write(GalleryDetailModel::retry);
    }

    /// The confirm button of the dialog.
    pub fn confirm(&self) {
        self.write(GalleryDetailModel::confirm);
    }

    /// The offer to read from the linked page was answered.
    pub fn read_from_answered(&self, read: bool) {
        self.write(|model| model.read_from_answered(read));
    }

    /// The dialog was dismissed.
    pub fn dismiss_dialog(&self) {
        self.write(GalleryDetailModel::dismiss_dialog);
    }

    /// The message was shown.
    pub fn dismiss_notice(&self) {
        self.write(GalleryDetailModel::dismiss_notice);
    }

    /// The label of the new download was picked: row `0` is the default
    /// group.
    pub fn pick_download_label(&self, row: u32, remember: bool) {
        let row = widen(row);
        self.write(|model| model.actions_mut().pick_download_label(row, remember));
    }

    /// The label question was dismissed.
    pub fn dismiss_sheet(&self) {
        self.write(|model| model.actions_mut().dismiss());
    }

    /// The message of the download was shown.
    pub fn dismiss_sheet_notice(&self) {
        self.write(|model| model.actions_mut().dismiss_notice());
    }

    /// The read button.
    pub fn read(&self) {
        self.write(GalleryDetailModel::read);
    }

    /// The download button.
    pub fn download(&self) {
        self.write(GalleryDetailModel::download);
    }

    /// The category chip.
    pub fn category(&self) {
        self.write(GalleryDetailModel::category);
    }

    /// The uploader chip.
    pub fn uploader(&self) {
        self.write(GalleryDetailModel::uploader);
    }

    /// The uploader chip's icon.
    pub fn block_uploader(&self) {
        self.write(GalleryDetailModel::block_uploader);
    }

    /// The information card.
    pub fn info(&self) {
        self.write(GalleryDetailModel::info);
    }

    /// The rating card.
    pub fn rate(&self) {
        self.write(GalleryDetailModel::rate);
    }

    /// The rating dialog's answer, in stars.
    pub fn rating_chosen(&self, stars: f32) {
        self.write(|model| model.rating_chosen(stars));
    }

    /// A newer version was picked.
    pub fn newer_version(&self, index: u32) {
        let index = widen(index);
        self.write(|model| model.newer_version(index));
    }

    /// The favorite button.
    pub fn favorite(&self) {
        self.write(GalleryDetailModel::favorite);
    }

    /// The row of the favorite question was picked, with the note typed there.
    pub fn pick_favorite_slot(&self, row: u32, note: &str) {
        let row = widen(row);
        self.write(|model| model.favorite_picked(row, note));
    }

    /// The removal of the download was confirmed.
    pub fn confirm_remove(&self, files: bool) {
        self.write(|model| model.confirm_remove(files));
    }

    /// The similar galleries button.
    pub fn similar(&self) {
        self.write(GalleryDetailModel::similar);
    }

    /// The archive button.
    pub fn archives(&self) {
        self.write(GalleryDetailModel::archives_tapped);
    }

    /// An archive option was picked.
    pub fn pick_archive(&self, source: u32) {
        let source = widen(source);
        self.write(|model| model.archive_chosen(source));
    }

    /// The torrent button.
    pub fn torrents(&self) {
        self.write(GalleryDetailModel::torrents_tapped);
    }

    /// A torrent was picked.
    pub fn pick_torrent(&self, index: u32) {
        let index = widen(index);
        self.write(|model| model.torrent_chosen(index));
    }

    /// A comment of the preview, its author or the footer was tapped.
    pub fn comments(&self) {
        self.write(GalleryDetailModel::comments_tapped);
    }

    /// A link of a previewed comment was tapped.
    pub fn comment_link(&self, url: &str) {
        self.write(|model| model.comment_link(url));
    }

    /// A tag was tapped: lists the galleries with it.
    pub fn tag_tapped(&self, tag: &str) {
        self.write(|model| model.tag_tapped(tag));
    }

    /// The entries of the long-press menu of `tag`, `namespace:text`.
    #[must_use]
    pub fn tag_menu(&self, tag: &str) -> Vec<TagMenuRow> {
        let catalog = self.access.catalog();
        self.access
            .read(|model: &GalleryDetailModel| {
                let translation = model.translate_tag(tag).map_or_else(
                    || tag.split_once(':').map_or(tag, |(_, text)| text).to_owned(),
                    |(_, text)| text,
                );
                let signed_in = model.detail().is_some_and(|detail| detail.api_uid >= 0);
                let vote = Self::vote_on(model, tag);
                tag_menu(tag, &translation, signed_in, vote)
                    .actions
                    .into_iter()
                    .map(|action| menu_row(catalog, tag, action))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// An entry of a tag's menu was picked.
    pub fn pick_tag_action(&self, tag: &str, action: TagAction) {
        match action {
            TagAction::Search => {
                self.write(|model| model.tag_tapped(tag));
            }
            TagAction::Copy => {
                self.write(|model| model.copy_text(tag));
            }
            TagAction::CopyTranslation => {
                self.write(|model| {
                    if let Some((_, text)) = model.translate_tag(tag) {
                        model.copy_text(&text);
                    }
                });
            }
            TagAction::Definition => {
                self.write(|model| model.tag_definition(tag));
            }
            TagAction::Filter => {
                self.write(|model| model.block_tag(tag));
            }
            TagAction::VoteUp => {
                self.write(|model| model.vote_tag(tag, 1));
            }
            TagAction::VoteDown => {
                self.write(|model| model.vote_tag(tag, -1));
            }
            TagAction::Withdraw => {
                let vote = self
                    .access
                    .read(|model: &GalleryDetailModel| Self::vote_on(model, tag))
                    .flatten();
                let value = match vote {
                    Some(Direction::Up) => -1,
                    Some(Direction::Down) => 1,
                    None => 0,
                };
                self.write(|model| model.vote_tag(tag, value));
            }
        }
    }

    /// The text of an information row was copied: copies it to the clipboard.
    pub fn copy(&self, text: &str) {
        self.write(|model| model.copy_text(text));
    }

    /// The gallery link of an information row was copied: copies it to the
    /// clipboard, which does not offer it back.
    pub fn copy_link(&self, url: &str) {
        self.write(|model| model.copy_link(url));
    }
}

fn menu_row(catalog: Catalog, tag: &str, action: Action) -> TagMenuRow {
    let _ = tag;
    let text = |key: Str| catalog.text(key).to_owned();
    let (action, label) = match action {
        Action::Search => (
            TagAction::Search,
            catalog
                .format(Str::SearchBarHint, &[ehviewer_i18n::Arg::Text(tag)])
                .unwrap_or_default(),
        ),
        Action::Copy => (TagAction::Copy, text(Str::ActionCopy)),
        Action::CopyTranslation => (TagAction::CopyTranslation, text(Str::CopyTrans)),
        Action::Definition => (TagAction::Definition, text(Str::ShowDefinition)),
        Action::Filter => (TagAction::Filter, text(Str::AddFilter)),
        Action::Vote(Direction::Up) => (TagAction::VoteUp, text(Str::TagVoteUp)),
        Action::Vote(Direction::Down) => (TagAction::VoteDown, text(Str::TagVoteDown)),
        Action::Withdraw(_) => (TagAction::Withdraw, text(Str::TagVoteWithdraw)),
    };
    TagMenuRow { action, label }
}
