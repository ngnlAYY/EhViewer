//! The gallery detail screen's model.
//!
//! [`GalleryDetailModel`] holds what the screen shows (the gallery from the
//! list, then the page) and runs the effects the domain decides:
//! `ehviewer_screen_rules::gallery_detail` for the load and the toolbar,
//! `gallery_detail_body` for the buttons, chips and rating. Requests run in the
//! entry's [`Scope`](crate::scope::Scope), one [`Slot`] per kind, so a
//! refresh supersedes the load in flight and a screen that left the stack gets
//! no answer.
//!
//! - **Load.** The model asks for the page whenever it shows neither a page nor
//!   an error: a cached page is shown at once, otherwise the page is fetched,
//!   cached and recorded in the history. A failed load shows its text; a tap
//!   retries.
//! - **Previews.** [`preview_shown`](GalleryDetailModel::preview_shown) loads
//!   the preview pages around a position, as many at a time as the download
//!   thread setting says, and
//!   [`previews_in_view`](GalleryDetailModel::previews_in_view) drops the
//!   waiting pages far from the positions on screen; with the aggressive preload
//!   setting every loaded preview also goes to the disk cache.
//!   [`preview_changes`](GalleryDetailModel::preview_changes) tells which
//!   positions got their image, and
//!   [`page_revision`](GalleryDetailModel::page_revision) when the tags and
//!   the comments preview may read differently.
//! - **Reading position.** The read button shows the page the reader stopped
//!   at, kept up to date by the stored reading positions.
//! - **Toolbar.** Share, add tag, refresh, clear the image cache, open in the
//!   browser and export as an archive; the screen waits while the archive is
//!   written. A platform request (the share sheet, the
//!   browser, the document picker) goes out as a `Command` and its answer comes
//!   back by tag.
//! - **Body.** Read and download, the category and uploader chips, the uploader
//!   filter, the information sheet and the rating. Read navigates to the
//!   reader destination.
//! - **Favorites.** The favorite changes of the host update the shown gallery;
//!   the favorite button changes the status as the gallery action sheet does
//!   ([`GalleryActions`]).
//! - **Downloads.** The download button follows the events of the download
//!   manager. It downloads the gallery, and the button of a downloaded gallery
//!   asks to remove the download, both as the gallery action sheet does.
//! - **Comments.** The body previews the first comments and opens the comments
//!   destination.
//! - **Torrents and archives.** The torrent button lists the torrents and a
//!   pick opens the magnet link; the archive button lists the options with the
//!   funds and a pick requests the archive (every pick is delivered), which opens as a zip, else goes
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
use ehviewer_effects::port;
use ehviewer_effects::request::Request as Platform;
use ehviewer_screen_rules::gallery_detail::{self as steps, Action, Viewer};

pub use previews::{Item, LoadState};
pub use view::{
    ArchiveLabel, ArchiveRow, Body, CommentsFooter, CommentsPreview, Content, CostLabel, Detail,
    Dialog, Favorite, Loaded, Notice, Rating, View,
};
pub(crate) use view::{list, open_reader};

use crate::base::Base;
use crate::env::{
    Details, DownloadEvent, DownloadFeed, Failure, FavoriteChange, FavoriteFeed, Lists, ReadFeed,
    Torrents,
};
use crate::gallery_actions::{GalleryActions, feed_next};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::Slot;
use deliver::read_next;
use previews::{Landed, Previews};
use run::take_cached_comments;
use transfers::Transfer;

enum Message {
    Fetched(Result<Arc<GalleryDetailPage>, Failure>),
    Voted(Result<Arc<GalleryDetailPage>, Failure>),
    Rated(Result<GalleryRating, Failure>),
    Cleared,
    Exported(Result<(), Failure>),
    Previews(Landed),
    Read(Box<dyn ReadFeed>, Option<(i64, i32)>),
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
    Detail(Arc<GalleryDetailPage>),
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
    reads: Slot,
    warms: Slot,
    torrents: Slot,
    archives: Slot,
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
    staged: Option<Arc<GalleryDetailPage>>,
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
    base: Base<Message>,
    slots: Slots,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
    picking: Option<Tag>,
    /// The tag of the link the browser was asked to open.
    browsing: Option<Tag>,
    transfer: Transfer,
    /// Whether an archive is being exported.
    exporting: bool,
    actions: GalleryActions,
    /// The gallery's download as the manager's events last told it.
    download: Drawn,
    /// The page the reader stopped at.
    read_page: i32,
    /// Moves when the tags or the comments of the page may read differently.
    page_revision: u64,
}

impl GalleryDetailModel {
    /// The screen of the gallery `gallery_id` with page token `token`, with the
    /// error text it kept across a restart, and its first load.
    #[must_use]
    pub fn new(context: &Context, gallery_id: i64, token: &str, saved: Option<&Saved>) -> Self {
        let details = context.env.details();
        let mut base = Base::new(context);
        let slots = Slots::default();
        let feed = details.favorites();
        base.spawn(&slots.favorites, feed_next(feed, Message::Favorite));
        let events = context.env.downloads().events();
        base.spawn(
            &slots.download_events,
            feed_next(events, deliver::downloaded),
        );
        // Subscribed before the position is read, so none is missed.
        base.spawn(&slots.reads, read_next(details.reads()));
        let read_page = details.read_page(gallery_id);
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
            base,
            slots,
            dialog: None,
            notice: None,
            picking: None,
            browsing: None,
            transfer: Transfer::new(context.env.transfers()),
            exporting: false,
            actions: GalleryActions::new(context),
            download,
            read_page,
            page_revision: 1,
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
            busy: self.transfer.loading_list() || self.exporting,
            actions: self.actions.view(),
        }
    }

    /// Moves when the [`tag_groups`](Self::tag_groups) or the
    /// [`comments_preview`](Self::comments_preview) may read differently: a
    /// renderer keeps what it made of them while it stands.
    #[must_use]
    pub const fn page_revision(&self) -> u64 {
        self.page_revision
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
            self.start_vote(Arc::clone(page), tag.to_owned(), vote);
            self.base.bump();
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
        self.base.bump();
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.base.bump();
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
        self.base.bump();
    }

    /// Opens `url` in the browser.
    fn browse(&mut self, url: String) {
        self.browsing = Some(self.base.ask(Platform::OpenUrl(url)));
    }
}

impl Model for GalleryDetailModel {
    fn saved(&self) -> Saved {
        Saved::GalleryDetail(self.error.clone())
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.base.message() {
            if self.deliver(message) {
                self.base.bump();
            }
        }
        let mut commands = self.base.take_commands();
        commands.extend(self.actions.pump());
        if let Some(note) = self.actions.take_fetched_note()
            && let Some(gallery) = self.summary_mut()
        {
            gallery.favorite_note = Some(note);
        }
        commands
    }

    fn answered(&mut self, tag: Tag, answer: Answer) {
        if self.actions.answered(tag, &answer) || self.opened(tag, &answer) {
            return;
        }
        if self.browsing == Some(tag) {
            self.browsing = None;
            if answer == Answer::Failed(port::Error::NoHandler) {
                self.notice = Some(Notice::NoBrowser);
                self.base.bump();
            }
            return;
        }
        if self.picking == Some(tag) {
            self.picking = None;
            if let Answer::Event(ehviewer_effects::event::Event::Picked { uri, .. }) = answer {
                self.document_picked(uri);
            }
        }
    }

    fn actions(&mut self) -> Option<&mut GalleryActions> {
        Some(&mut self.actions)
    }

    fn on_resume(&mut self) {
        self.read_page = self.details.read_page(self.gallery_id);
        if let Shown::Detail(page) = &mut self.shown {
            take_cached_comments(self.details.as_ref(), page);
        }
        // The display settings may have changed on the screen above.
        self.page_revision += 1;
        self.base.bump();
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
