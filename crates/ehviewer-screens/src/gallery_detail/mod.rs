//! The gallery detail screen's model.
//!
//! [`GalleryDetailModel`] holds what the screen shows (the gallery from the
//! list, then the page) and runs the effects the domain decides:
//! `ehviewer_domain::screen::gallery_detail` for the load and the toolbar,
//! `gallery_detail_body` for the buttons, chips and rating. Requests run in the
//! entry's [`Scope`], one [`Slot`] per kind, so a refresh supersedes the load
//! in flight and a screen that left the stack gets no answer.
//!
//! - **Load.** The model asks for the page whenever it shows neither a page nor
//!   an error: a cached page is shown at once, otherwise the page is fetched,
//!   cached and recorded in the history. A failed load shows its text; a tap
//!   retries.
//! - **Previews.** [`preview_shown`](GalleryDetailModel::preview_shown) loads
//!   the preview pages around a position, as many at a time as the download
//!   thread setting says; with the aggressive preload setting every loaded
//!   preview also goes to the disk cache.
//! - **Toolbar.** Share, add tag, refresh, clear the image cache, open in the
//!   browser and export as an archive. A platform request (the share sheet, the
//!   browser, the document picker) goes out as a `Command` and its answer comes
//!   back by tag.
//! - **Body.** Read and download, the category and uploader chips, the uploader
//!   filter, the information sheet and the rating. A reader is not a
//!   destination of the back stack: [`take_reader_requests`](GalleryDetailModel::take_reader_requests)
//!   hands the host what to open.
//! - **Favorites.** The favorite changes of the host update the shown gallery.
//!
//! The model keeps the text of a shown error across a restart; the page is read
//! from the cache or the site again.

mod body;
mod previews;
mod run;
mod view;

use std::sync::Arc;

use ehviewer_domain::contracts::{GalleryDetailPage, GalleryItemSummary, GalleryRating};
use ehviewer_domain::preview_paging::Load;
use ehviewer_domain::screen::gallery_detail::{self as steps, Action, Viewer};
use ehviewer_effects::request::Uri;
use ehviewer_thumbnail::request::Request;

pub use previews::{Item, LoadState};
pub use view::{
    Body, Content, Detail, Dialog, Favorite, Loaded, Notice, Rating, ReaderRequest, View,
};

use crate::env::{Details, Failure, FavoriteChange, FavoriteFeed, Fetched, Lists};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag, Target};
use crate::scope::{Scope, Slot};
use crate::view::Changes;
use previews::{Landed, Previews};

enum Message {
    Fetched(Result<Fetched, Failure>),
    Voted(Result<GalleryDetailPage, Failure>),
    Rated(Result<GalleryRating, Failure>),
    Cleared,
    Exported {
        target: Uri,
        result: Result<(), Failure>,
    },
    DownloadStarted(Result<(), Failure>),
    Previews(Landed),
    Favorite(Box<dyn FavoriteFeed>, Option<FavoriteChange>),
    Warmed,
}

/// What the screen shows of the gallery.
enum Shown {
    Nothing,
    Listed(Box<GalleryItemSummary>),
    Detail(Box<GalleryDetailPage>),
}

/// The slots of the screen's requests.
#[derive(Default)]
struct Slots {
    loads: Slot,
    votes: Slot,
    ratings: Slot,
    clears: Slot,
    exports: Slot,
    downloads: Slot,
    favorites: Slot,
    warms: Slot,
}

/// The model of a gallery's detail screen.
pub struct GalleryDetailModel {
    details: Arc<dyn Details>,
    lists: Arc<dyn Lists>,
    gallery_id: i64,
    token: String,
    url: String,
    link_page: i32,
    shown: Shown,
    error: String,
    /// The page the effects of the action being run act on.
    staged: Option<GalleryDetailPage>,
    staged_rating: Option<GalleryRating>,
    /// The tags a vote sends.
    voting: String,
    /// The stars of the rating being sent.
    stars: f32,
    /// Whether the load was asked for with these facts: a page shows, an error
    /// shows.
    asked: Option<(bool, bool)>,
    content_shown: bool,
    previews: Previews,
    scope: Scope<Message>,
    slots: Slots,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
    picking: Option<Tag>,
    next_tag: Tag,
    readers: Vec<ReaderRequest>,
    commands: Vec<Command>,
    changes: Changes,
}

impl GalleryDetailModel {
    /// The screen of the gallery `gallery_id` with page token `token`, with the
    /// error text it kept across a restart, and its first load.
    #[must_use]
    pub fn new(context: &Context, gallery_id: i64, token: &str, saved: Option<&Saved>) -> Self {
        let details = context.env.details();
        let mut scope = Scope::new(context.env.handle());
        let slots = Slots::default();
        let feed = details.favorites();
        scope.spawn(&slots.favorites, feed_next(feed));
        let mut model = Self {
            url: details.url(gallery_id, token),
            details,
            lists: context.env.lists(),
            gallery_id,
            token: token.to_owned(),
            link_page: 0,
            shown: Shown::Nothing,
            error: match saved {
                Some(Saved::GalleryDetail(error)) => error.clone(),
                _ => String::new(),
            },
            staged: None,
            staged_rating: None,
            voting: String::new(),
            stars: 0.0,
            asked: None,
            content_shown: false,
            previews: Previews::new(&ehviewer_domain::contracts::GalleryPreviewPage {
                previews: Vec::new(),
                total: 0,
            }),
            scope,
            slots,
            dialog: None,
            notice: None,
            picking: None,
            next_tag: 0,
            readers: Vec::new(),
            commands: Vec::new(),
            changes: context.changes.clone(),
        };
        model.settle();
        model
    }

    /// Shows the gallery the list gave until its page loads; a failed load
    /// records it in the history.
    #[must_use]
    pub fn listed(mut self, gallery: GalleryItemSummary) -> Self {
        if matches!(self.shown, Shown::Nothing) {
            self.shown = Shown::Listed(Box::new(gallery));
            self.settle();
        }
        self
    }

    /// The page a link opened the screen at, from one; the screen offers to
    /// read from it once the gallery shows.
    #[must_use]
    pub fn at_page(mut self, page: i32) -> Self {
        self.link_page = page;
        self.content_shown = false;
        self.settle();
        self
    }

    /// What the screen shows.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            body: self.body(),
            dialog: self.dialog.clone(),
            notice: self.notice.clone(),
        }
    }

    /// The images to load into the caches while the preview at `index` shows.
    #[must_use]
    pub fn prefetch(&self, index: usize) -> Vec<Request> {
        self.previews.prefetch(index)
    }

    /// The preview at `position` shows: loads the preview pages it needs.
    pub fn preview_shown(&mut self, position: i32) {
        for (load, key) in self.previews.wanted(position) {
            self.load_previews(load, key);
        }
        self.changes.bump();
    }

    /// Loads the previews again after a failure.
    pub fn retry_previews(&mut self) {
        if let Some((load, key)) = self.previews.failed_load() {
            self.load_previews(load, key);
        }
        self.changes.bump();
    }

    /// The galleries to open in the reader since the last call.
    pub fn take_reader_requests(&mut self) -> Vec<ReaderRequest> {
        std::mem::take(&mut self.readers)
    }

    /// The share button.
    pub fn share(&mut self) {
        self.act(Action::SharePicked);
    }

    /// The add tag button.
    pub fn add_tag(&mut self) {
        let viewer = match &self.shown {
            Shown::Detail(page) => Viewer::Loaded {
                guest: page.detail.api_uid < 0,
            },
            _ => Viewer::Pending,
        };
        self.act(Action::AddTagPicked(viewer));
    }

    /// The tags the add tag dialog gave; none votes nothing.
    pub fn tags_chosen(&mut self, tags: &[String]) {
        if self.dialog == Some(Dialog::AddTags) {
            self.dialog = None;
            self.voting = tags.join(",");
            self.act(Action::TagsChosen {
                empty: tags.is_empty(),
            });
        }
    }

    /// Votes `tag` of the loaded page: `1` up, `-1` down, `0` withdraws.
    pub fn vote_tag(&mut self, tag: &str, vote: i32) {
        if let Shown::Detail(page) = &self.shown {
            self.start_vote((**page).clone(), tag.to_owned(), vote);
            self.changes.bump();
        }
    }

    /// The refresh button.
    pub fn refresh(&mut self) {
        self.act(Action::RefreshPicked);
    }

    /// The clear image cache button.
    pub fn clear_cache(&mut self) {
        self.act(Action::ClearCachePicked {
            loaded: matches!(self.shown, Shown::Detail(_)),
        });
    }

    /// The open with other app button.
    pub fn open_browser(&mut self) {
        self.act(Action::BrowserPicked);
    }

    /// The export as archive button.
    pub fn export(&mut self) {
        let finished = self
            .details
            .download(self.gallery_id)
            .is_some_and(|download| {
                download.state == ehviewer_domain::download::DownloadState::Finished
            });
        self.act(Action::ExportPicked { finished });
    }

    /// The error was tapped.
    pub fn retry(&mut self) {
        self.act(Action::RetryTapped);
    }

    /// The confirm button of the shown dialog.
    pub fn confirm(&mut self) {
        match self.dialog.take() {
            Some(Dialog::ConfirmClearCache) => self.act(Action::ClearConfirmed),
            Some(Dialog::FilterUploader { .. }) => self.filter_confirmed(),
            Some(dialog) => self.dialog = Some(dialog),
            None => {}
        }
    }

    /// The offer to read from the linked page was answered.
    pub fn read_from_answered(&mut self, read: bool) {
        if matches!(self.dialog, Some(Dialog::ReadFrom { .. })) {
            self.dialog = None;
            self.act(Action::ReadFromAnswered { read });
        }
    }

    /// The shown dialog was dismissed.
    pub fn dismiss_dialog(&mut self) {
        self.dialog = None;
        self.changes.bump();
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.changes.bump();
    }

    fn failed(&self) -> bool {
        !self.error.trim().is_empty()
    }

    /// Runs the actions the screen's state asks for: the load while no page
    /// and no error shows, and the offer to read from the linked page once.
    fn settle(&mut self) {
        loop {
            if !self.content_shown && self.summary().is_some() {
                self.content_shown = true;
                for effect in steps::update(Action::ContentShown {
                    linked: self.link_page != 0,
                }) {
                    self.run(effect);
                }
            }
            let key = (matches!(self.shown, Shown::Detail(_)), self.failed());
            if self.asked == Some(key) {
                break;
            }
            self.asked = Some(key);
            self.staged = self.details.cached(self.gallery_id);
            let load = Action::LoadAsked {
                shown: key.0,
                failed: key.1,
                cached: self.staged.is_some(),
            };
            for effect in steps::update(load) {
                self.run(effect);
            }
            self.staged = None;
        }
    }

    fn act(&mut self, action: Action) {
        for effect in steps::update(action) {
            self.run(effect);
        }
        self.settle();
        self.changes.bump();
    }

    fn command(&mut self, request: ehviewer_effects::request::Request) -> Tag {
        let tag = self.next_tag;
        self.next_tag += 1;
        self.commands.push(Command::Platform { request, tag });
        tag
    }

    fn load_previews(&mut self, load: Load, key: i32) {
        let pages = self.previews.pages_of(load, key);
        if pages.is_empty() {
            return;
        }
        self.previews.begin(load, key, &pages);
        let threads = self.details.preview_settings().threads;
        let details = Arc::clone(&self.details);
        let (gallery_id, token) = (self.gallery_id, self.token.clone());
        let slot = Slot::default();
        self.scope.spawn(&slot, async move {
            Message::Previews(previews::read(details, gallery_id, token, pages, threads).await)
        });
    }

    fn deliver(&mut self, message: Message) {
        match message {
            Message::Fetched(result) => self.fetched(result),
            Message::Voted(result) => self.voted(result),
            Message::Rated(result) => self.rated(result),
            Message::Cleared => self.notice = Some(Notice::CacheCleared),
            Message::Exported { target, result } => self.exported(&target, result.is_err()),
            Message::DownloadStarted(result) => {
                if let Err(failure) = result {
                    self.notice = Some(Notice::DownloadFailed(failure));
                }
            }
            Message::Previews(landed) => self.previews_landed(landed),
            Message::Favorite(feed, change) => self.favorite(feed, change),
            Message::Warmed => {}
        }
        self.settle();
    }

    fn previews_landed(&mut self, landed: Landed) {
        let fresh = self.previews.landed(landed);
        if self.details.preview_settings().aggressive {
            for preview in &fresh {
                self.warm(Request::preview(preview).just_download());
            }
        }
    }

    fn warm(&mut self, request: Request) {
        let details = Arc::clone(&self.details);
        self.scope.spawn(&self.slots.warms, async move {
            details.warm(request).await;
            Message::Warmed
        });
    }

    fn favorite(&mut self, feed: Box<dyn FavoriteFeed>, change: Option<FavoriteChange>) {
        let Some(change) = change else { return };
        if change.gallery_id == self.gallery_id
            && let Some(gallery) = self.summary_mut()
        {
            gallery.favorite_slot = change.slot;
            gallery.favorite_name = change.name;
            gallery.favorite_note = change.note;
        }
        self.scope.spawn(&self.slots.favorites, feed_next(feed));
    }
}

/// Waits for the next favorite change; the feed goes on with the message.
async fn feed_next(mut feed: Box<dyn FavoriteFeed>) -> Message {
    let change = feed.next().await;
    Message::Favorite(feed, change)
}

impl Model for GalleryDetailModel {
    fn saved(&self) -> Saved {
        Saved::GalleryDetail(self.error.clone())
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            self.deliver(message);
            self.changes.bump();
        }
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, tag: Tag, answer: Answer) {
        if self.picking == Some(tag) {
            self.picking = None;
            if let Answer::Event(ehviewer_effects::event::Event::Picked { uri, .. }) = answer {
                self.document_picked(uri);
            }
        }
    }
}

/// The destination of a link to a gallery's list of galleries.
fn list(mode: i32, category: i32, keyword: Option<String>) -> Target {
    Target::GalleryList(crate::navigator::Query {
        mode,
        previous: None,
        next: None,
        seek: None,
        range: 0,
        category,
        keyword,
        image_hash: None,
        language: -1,
        advanced_search: -1,
        minimum_rating: -1,
        page_from: -1,
        page_to: -1,
    })
}

#[cfg(test)]
mod body_tests;
#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod tests;
