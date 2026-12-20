//! The gallery detail screen's model.
//!
//! [`GalleryDetailModel`] holds what the screen shows (the gallery from the
//! list, then the page) and runs the effects the domain decides:
//! `ehviewer_screen_rules::gallery_detail` for the load and the toolbar,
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
//!   filter, the information sheet and the rating. Read navigates to the
//!   reader destination.
//! - **Favorites.** The favorite changes of the host update the shown gallery;
//!   the favorite button changes the status where the default slot says or
//!   asks.
//! - **Downloads.** The download button follows the events of the download
//!   manager. It downloads the gallery as the gallery action sheet does
//!   ([`GalleryActions`]); the button of a downloaded gallery asks to remove
//!   the download.
//! - **Comments.** The body previews the first comments and opens the comments
//!   destination.
//! - **Torrents and archives.** The torrent button lists the torrents and a
//!   pick opens the magnet link; the archive button lists the options with the
//!   funds and a pick requests the archive, which opens as a zip, else goes
//!   to the download manager; with the metadata setting the gallery's metadata
//!   file is written to its download directory once the address was delivered.
//!
//! The model keeps the text of a shown error across a restart; the page is read
//! from the cache or the site again.

mod actions;
mod body;
mod deliver;
mod previews;
mod run;
mod tags;
mod transfers;
mod view;

use std::sync::Arc;

use ehviewer_domain::contracts::{
    ArchiveListPage, GalleryDetailPage, GalleryItemSummary, GalleryRating,
};
use ehviewer_domain::preview_paging::Load;
use ehviewer_effects::request::Uri;
use ehviewer_screen_rules::gallery_detail::{self as steps, Action, Viewer};
use ehviewer_thumbnail::request::Request;

pub use previews::{Item, LoadState};
pub use view::{
    ArchiveLabel, ArchiveRow, Body, CommentsFooter, CommentsPreview, Content, CostLabel, Detail,
    Dialog, Favorite, Loaded, Notice, Rating, Transferring, View,
};
pub(crate) use view::{list, open_reader};

use crate::env::{
    Details, DownloadEvent, DownloadFeed, Failure, FavoriteChange, FavoriteFeed, Fetched, Lists,
    Torrents,
};
use crate::gallery_actions::GalleryActions;
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::view::Changes;
use deliver::{download_next, feed_next};
use previews::{Landed, Previews};
use transfers::Transfer;

enum Message {
    Fetched(Result<Fetched, Failure>),
    Voted(Result<GalleryDetailPage, Failure>),
    Rated(Result<GalleryRating, Failure>),
    Cleared,
    Exported {
        target: Uri,
        result: Result<(), Failure>,
    },
    Previews(Landed),
    Note(Result<String, Failure>),
    FavoriteChanged {
        adding: bool,
        result: Result<bool, Failure>,
    },
    Removed(Result<(), Failure>),
    Favorite(Box<dyn FavoriteFeed>, Option<FavoriteChange>),
    Download(Box<dyn DownloadFeed>, Option<Box<DownloadEvent>>),
    Warmed,
    Torrents(Result<Torrents, Failure>),
    Archives(Result<ArchiveListPage, Failure>),
    ArchiveRequested(Result<Option<String>, Failure>),
    ArchiveMetadata(Result<(), Failure>),
}

/// The state and the page count of the gallery's download; `None` without a
/// download.
type Drawn = Option<(ehviewer_domain::download::DownloadState, i32)>;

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
    favorites: Slot,
    download_events: Slot,
    notes: Slot,
    changes: Slot,
    removals: Slot,
    warms: Slot,
    torrents: Slot,
    archives: Slot,
    requests: Slot,
    metadata: Slot,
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
    error: Option<Failure>,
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
    /// Whether the favorite dialog offers removing, while the note loads.
    favoring: Option<bool>,
    next_tag: Tag,
    commands: Vec<Command>,
    transfer: Transfer,
    actions: GalleryActions,
    changes: Changes,
    /// The gallery's download as the manager's events last told it.
    download: Drawn,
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
        let events = context.env.downloads().events();
        scope.spawn(&slots.download_events, download_next(events));
        let download = details
            .download(gallery_id)
            .map(|download| (download.state, download.pages));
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
                _ => None,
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
            favoring: None,
            next_tag: 0,
            commands: Vec::new(),
            transfer: Transfer::new(context.env.transfers()),
            actions: GalleryActions::new(context),
            changes: context.changes.clone(),
            download,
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

    /// The page index a link opened the screen at; `0` names none. The screen
    /// offers to read from it once the gallery shows.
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
            actions: self.actions.view(),
        }
    }

    /// The download of the gallery, for the answer to its label question.
    pub const fn actions_mut(&mut self) -> &mut GalleryActions {
        &mut self.actions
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
            Some(Dialog::FilterTag { tag }) => self.filter_tag_confirmed(&tag),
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

    /// The load failure to show: a failure without a text shows nothing.
    fn shown_error(&self) -> Option<&Failure> {
        self.error
            .as_ref()
            .filter(|failure| failure.key().is_some() || !failure.message().trim().is_empty())
    }

    fn failed(&self) -> bool {
        self.shown_error().is_some()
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
}

impl Model for GalleryDetailModel {
    fn saved(&self) -> Saved {
        Saved::GalleryDetail(self.error.clone())
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            if self.deliver(message) {
                self.changes.bump();
            }
        }
        let mut commands = std::mem::take(&mut self.commands);
        commands.extend(self.actions.pump());
        commands
    }

    fn answered(&mut self, tag: Tag, answer: Answer) {
        if self.actions.answered(tag, &answer) || self.opened(tag, &answer) {
            return;
        }
        if self.picking == Some(tag) {
            self.picking = None;
            if let Answer::Event(ehviewer_effects::event::Event::Picked { uri, .. }) = answer {
                self.document_picked(uri);
            }
        }
    }
}

#[cfg(test)]
mod action_tests;
#[cfg(test)]
mod body_tests;
#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod tag_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod transfer_tests;
