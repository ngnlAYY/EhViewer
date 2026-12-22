//! The effects the load and the toolbar decide.

use std::sync::Arc;

use ehviewer_domain::contracts::GalleryDetailPage;
use ehviewer_domain::gallery_rules::suitable_title;
use ehviewer_effects::request::{Request as Platform, Uri};
use ehviewer_screen_rules::gallery_detail::{self as steps, Action, Effect, Fetch};
use ehviewer_thumbnail::request::Request;

use super::view::open_reader;
use super::view::{Dialog, Notice};
use super::{GalleryDetailModel, Message, Shown};
use crate::env::{Details, Failure, Fetched};

/// The media type of the exported comic book archive.
const EXPORT_CBZ_MIME: &str = "application/vnd.comicbook+zip";

impl GalleryDetailModel {
    /// Runs one effect of the load or the toolbar.
    pub(super) fn run(&mut self, effect: Effect) {
        match (effect, &self.staged, &self.shown) {
            (Effect::FetchDetail, ..) => self.fetch(),
            (Effect::CacheDetail, Some(page), _) => self.details.cache(Arc::clone(page)),
            (Effect::RecordHistory, Some(page), _) => self
                .details
                .record_history(page.detail.gallery_info.clone()),
            (Effect::RecordListed, _, Shown::Listed(gallery)) => {
                self.details.record_history((**gallery).clone());
            }
            (Effect::ShowDetail, ..) => self.show_detail(),
            (Effect::PreloadPreviews, ..) => self.preload_previews(),
            (Effect::ClearError, ..) => self.error = None,
            (Effect::ShareLink, ..) => {
                self.base.ask(Platform::ShareText(self.url.clone()));
            }
            (Effect::RememberLink, ..) => self.details.remember_link(&self.url),
            (Effect::SaySignInFirst, ..) => self.notice = Some(Notice::SignInFirst),
            (Effect::AskTags, ..) => self.dialog = Some(Dialog::AddTags),
            (Effect::VoteTags, _, Shown::Detail(page)) => {
                let page = Arc::clone(page);
                let tags = std::mem::take(&mut self.voting);
                self.start_vote(page, tags, 1);
            }
            (Effect::SayVoted, ..) => self.notice = Some(Notice::TagsVoted),
            (Effect::ForgetCached, ..) => self.details.forget(self.gallery_id),
            (Effect::ShowListed, _, Shown::Detail(page)) => {
                self.shown = Shown::Listed(Box::new(page.detail.gallery_info.clone()));
                self.page_revision += 1;
            }
            (Effect::ConfirmClear, ..) => self.dialog = Some(Dialog::ConfirmClearCache),
            (Effect::ClearCache, ..) => {
                if let Some(gallery) = self.summary().cloned() {
                    let details = Arc::clone(&self.details);
                    self.base.spawn(&self.slots.clears, async move {
                        details.clear_image_cache(gallery).await;
                        Message::Cleared
                    });
                }
            }
            (Effect::OpenBrowser, ..) => {
                self.browse(self.url.clone());
            }
            (Effect::SayDownloadFirst, ..) => self.dialog = Some(Dialog::DownloadFirst),
            (Effect::AskDocument, ..) => {
                let shown = self.summary();
                let title = suitable_title(
                    shown.map(|gallery| gallery.title.as_str()),
                    shown.and_then(|gallery| gallery.title_japanese.as_deref()),
                    self.japanese_title(),
                );
                let tag = self.base.ask(Platform::CreateDocument {
                    name: format!("{title}.cbz"),
                    mime: EXPORT_CBZ_MIME.to_owned(),
                });
                self.picking = Some(tag);
            }
            (Effect::OfferReadFrom, ..) => {
                self.dialog = Some(Dialog::ReadFrom {
                    page: self.link_page,
                });
            }
            (Effect::OpenReader, ..) => {
                if let Some(gallery) = self.summary().cloned() {
                    self.base.command(open_reader(&gallery, self.link_page));
                }
            }
            _ => {}
        }
    }

    fn fetch(&mut self) {
        let work = self.details.fetch(self.gallery_id, self.token.clone());
        self.base.spawn(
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
            Err(failure) => (Fetch::Failed { listed }, Some(failure)),
        };
        if let Some(failure) = error {
            self.error = Some(failure);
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
            self.previews.replace(&page.previews);
        }
        self.transfer.forget();
        self.shown = Shown::Detail(page);
        self.page_revision += 1;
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
    pub(super) fn start_vote(&mut self, page: Arc<GalleryDetailPage>, tags: String, vote: i32) {
        let work = self.details.vote_tags(page, tags, vote);
        self.base
            .spawn(&self.slots.votes, async move { Message::Voted(work.await) });
    }

    /// A vote ended.
    pub(super) fn voted(&mut self, result: Result<Arc<GalleryDetailPage>, Failure>) {
        let failed = result.is_err();
        match result {
            // The vote started from a page whose comments may be older now.
            Ok(mut page) => {
                take_cached_comments(self.details.as_ref(), &mut page);
                self.staged = Some(page);
            }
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
            let work = self.details.export_archive(gallery, dirname, target);
            self.exporting = true;
            self.base.spawn(
                &self.slots.exports,
                async move { Message::Exported(work.await) },
            );
        }
        self.base.bump();
    }

    /// The export ended.
    pub(super) fn exported(&mut self, failed: bool) {
        self.exporting = false;
        for effect in steps::update(Action::ExportFinished { failed }) {
            match effect {
                Effect::SayExported => self.notice = Some(Notice::Exported),
                Effect::SayExportFailed => self.notice = Some(Notice::ExportFailed),
                _ => {}
            }
        }
    }
}

/// Gives `page` the comments of the cached page of its gallery, which the
/// comments screen writes; the rest of `page` is as it was.
pub(super) fn take_cached_comments(details: &dyn Details, page: &mut Arc<GalleryDetailPage>) {
    if let Some(cached) = details.cached(page.detail.gallery_info.gallery_id)
        && cached.comments != page.comments
    {
        Arc::make_mut(page).comments = cached.comments.clone();
    }
}
