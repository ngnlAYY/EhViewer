//! The effects the load and the toolbar decide.

use std::sync::Arc;

use ehviewer_domain::contracts::GalleryDetailPage;
use ehviewer_domain::screen::gallery_detail::{self as steps, Action, Effect, Fetch};
use ehviewer_effects::request::{Request as Platform, Uri};
use ehviewer_thumbnail::request::Request;

use super::view::{Dialog, Notice};
use super::{GalleryDetailModel, Message, Previews, ReaderRequest, Shown};
use crate::env::{Failure, Fetched};

/// The media type of the exported archive.
const ARCHIVE_MIME: &str = "application/vnd.comicbook+zip";

impl GalleryDetailModel {
    /// Runs one effect of the load or the toolbar.
    pub(super) fn run(&mut self, effect: Effect) {
        match effect {
            Effect::FetchDetail => self.fetch(),
            Effect::CacheDetail => {
                if let Some(page) = &self.staged {
                    self.details.cache(page.clone());
                }
            }
            Effect::RecordHistory => {
                if let Some(page) = &self.staged {
                    self.details
                        .record_history(page.detail.gallery_info.clone());
                }
            }
            Effect::RecordListed => {
                if let Shown::Listed(gallery) = &self.shown {
                    self.details.record_history((**gallery).clone());
                }
            }
            Effect::ShowDetail => self.show_detail(),
            Effect::PreloadPreviews => self.preload_previews(),
            Effect::ClearError => self.error.clear(),
            Effect::ShareLink => {
                self.command(Platform::ShareText(self.url.clone()));
            }
            Effect::RememberLink => self.details.remember_link(&self.url),
            Effect::SaySignInFirst => self.notice = Some(Notice::SignInFirst),
            Effect::AskTags => self.dialog = Some(Dialog::AddTags),
            Effect::VoteTags => {
                if let Shown::Detail(page) = &self.shown {
                    let tags = std::mem::take(&mut self.voting);
                    self.start_vote((**page).clone(), tags, 1);
                }
            }
            Effect::SayVoted => self.notice = Some(Notice::TagsVoted),
            Effect::ForgetCached => self.details.forget(self.gallery_id),
            Effect::ShowListed => {
                if let Shown::Detail(page) = &self.shown {
                    self.shown = Shown::Listed(Box::new(page.detail.gallery_info.clone()));
                }
            }
            Effect::ConfirmClear => self.dialog = Some(Dialog::ConfirmClearCache),
            Effect::ClearCache => {
                if let Some(gallery) = self.summary().cloned() {
                    let details = Arc::clone(&self.details);
                    self.scope.spawn(&self.slots.clears, async move {
                        details.clear_image_cache(gallery).await;
                        Message::Cleared
                    });
                }
            }
            Effect::OpenBrowser => {
                self.command(Platform::OpenUrl(self.url.clone()));
            }
            Effect::SayDownloadFirst => self.dialog = Some(Dialog::DownloadFirst),
            Effect::AskDocument => {
                let title = self
                    .summary()
                    .map(|gallery| gallery.title.clone())
                    .unwrap_or_default();
                let tag = self.command(Platform::CreateDocument {
                    name: format!("{title}.cbz"),
                    mime: ARCHIVE_MIME.to_owned(),
                });
                self.picking = Some(tag);
            }
            // The error text is kept when the load fails; the notices and the
            // document's removal follow the answer of the vote, the cache
            // clearing and the export.
            Effect::ShowError
            | Effect::SayVoteFailed
            | Effect::SayCleared
            | Effect::ExportArchive
            | Effect::SayExported
            | Effect::SayExportFailed
            | Effect::DeleteDocument => {}
            Effect::OfferReadFrom => {
                self.dialog = Some(Dialog::ReadFrom {
                    page: self.link_page,
                });
            }
            Effect::OpenReader => {
                if let Some(gallery) = self.summary().cloned() {
                    self.readers.push(ReaderRequest {
                        gallery,
                        page: self.link_page,
                    });
                }
            }
        }
    }

    fn fetch(&mut self) {
        let work = self.details.fetch(self.gallery_id, self.token.clone());
        self.scope.spawn(
            &self.slots.loads,
            async move { Message::Fetched(work.await) },
        );
    }

    /// The page the load asked for arrived.
    pub(super) fn fetched(&mut self, result: Result<Fetched, Failure>) {
        let listed = matches!(self.shown, Shown::Listed(_));
        let (fetch, error) = match result {
            Ok(Fetched { page, notice }) => {
                self.staged = Some(page);
                if let Some(text) = notice {
                    self.notice = Some(Notice::Event(text));
                }
                (Fetch::Page, None)
            }
            Err(failure) => (Fetch::Failed { listed }, Some(failure.to_string())),
        };
        if let Some(text) = error {
            self.error = text;
        }
        for effect in steps::update(Action::DetailFetched(fetch)) {
            self.run(effect);
        }
    }

    /// The staged page shows; its previews preload when the setting asks.
    fn show_detail(&mut self) {
        let Some(page) = self.staged.take() else {
            return;
        };
        if !self.previews.is_of(&page.previews) {
            self.previews = Previews::new(&page.previews);
        }
        self.transfer.forget();
        self.shown = Shown::Detail(Box::new(page));
        let preload = self.details.preview_settings().aggressive;
        for effect in steps::update(Action::DetailShown { preload }) {
            self.run(effect);
        }
    }

    fn preload_previews(&mut self) {
        let Shown::Detail(page) = &self.shown else {
            return;
        };
        let requests: Vec<Request> = page
            .previews
            .previews
            .iter()
            .map(|preview| Request::preview(preview).just_download())
            .collect();
        for request in requests {
            self.warm(request);
        }
    }

    /// Votes `tags` of `page`'s gallery.
    pub(super) fn start_vote(&mut self, page: GalleryDetailPage, tags: String, vote: i32) {
        let work = self.details.vote_tags(page, tags, vote);
        self.scope
            .spawn(&self.slots.votes, async move { Message::Voted(work.await) });
    }

    /// A vote ended.
    pub(super) fn voted(&mut self, result: Result<GalleryDetailPage, Failure>) {
        let failed = result.is_err();
        match result {
            Ok(page) => self.staged = Some(page),
            Err(failure) => self.notice = Some(Notice::VoteFailed(failure)),
        }
        for effect in steps::update(Action::TagsVoted { failed }) {
            self.run(effect);
        }
    }

    /// The document picker closed.
    pub(super) fn document_picked(&mut self, document: Option<Uri>) {
        let dirname = self
            .details
            .download(self.gallery_id)
            .and_then(|download| download.dirname);
        let action = Action::DocumentPicked {
            chosen: document.is_some(),
            dirname: dirname.is_some(),
        };
        if let (Some(target), Some(dirname)) = (document, dirname)
            && steps::update(action).contains(&Effect::ExportArchive)
            && let Some(gallery) = self.summary().cloned()
        {
            let work = self
                .details
                .export_archive(gallery, dirname, target.clone());
            self.scope.spawn(&self.slots.exports, async move {
                Message::Exported {
                    target,
                    result: work.await,
                }
            });
        }
        self.changes.bump();
    }

    /// The export ended.
    pub(super) fn exported(&mut self, target: &Uri, failed: bool) {
        for effect in steps::update(Action::ExportFinished { failed }) {
            match effect {
                Effect::SayExported => self.notice = Some(Notice::Exported),
                Effect::DeleteDocument => self.details.delete_document(target),
                Effect::SayExportFailed => self.notice = Some(Notice::ExportFailed),
                _ => {}
            }
        }
    }
}
