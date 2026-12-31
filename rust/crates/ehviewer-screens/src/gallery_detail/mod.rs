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
//!   the preview pages a position needs,
//!   [`previews_in_view`](GalleryDetailModel::previews_in_view) drops the
//!   waiting pages far from the positions on screen and
//!   [`preview_changes`](GalleryDetailModel::preview_changes) tells which
//!   positions got their image.
//! - **Reading position.** The read button shows the page the reader stopped
//!   at, kept up to date by the stored reading positions.
//! - **Toolbar.** Share, add tag, refresh, clear the image cache, open in the
//!   browser and export as an archive; the screen waits while the archive is
//!   written. A platform request (the share sheet, the browser, the document
//!   picker) goes out as a `Command` and its answer comes back by tag.
//! - **Body.** Read and download, the category and uploader chips, the uploader
//!   filter, the information sheet and the rating.
//! - **Favorites.** The favorite changes of the host update the shown gallery;
//!   the favorite button changes the status as the gallery action sheet does
//!   ([`GalleryActions`]).
//! - **Versions.** Picking a newer version records that the user went to it
//!   from this gallery. Each time the page shows, the gallery takes the reading
//!   position of an earlier version if it has none, which moves the read button
//!   through the stored positions. The newest version the host knows joins the
//!   page's newer versions when the page lists none as new.
//! - **Updates.** A downloaded gallery whose newest version is not downloaded,
//!   and a gallery that is not downloaded while an earlier version is, show a
//!   card with the quick judgement of the update, from the page's own preview
//!   tokens first. [`GalleryDetailModel::open_update`] opens the update dialog
//!   (`crate::gallery_update`).
//! - **Downloads.** The download button follows the events of the download
//!   manager. It downloads the gallery or updates an outdated download; for any
//!   other downloaded gallery it asks to remove the download. Both happen as in
//!   the gallery action sheet.
//! - **Comments.** The body previews the first comments and opens the comments
//!   destination.
//! - **Torrents and archives.** The torrent button lists the torrents and a
//!   pick opens the magnet link; the archive button lists the options with the
//!   funds and a pick requests the archive, which opens as a zip, else goes to
//!   the download manager; with the metadata setting the gallery's metadata
//!   file is written to its download directory once the address was delivered.
//!
//! The model keeps the text of a shown error across a restart, and on a screen
//! a row opened the gallery above it, which shows before the page does; the
//! page is read from the cache or the site again.

mod actions;
mod body;
mod deliver;
mod inputs;
mod previews;
mod restore;
mod run;
mod tags;
mod transfers;
mod updates;
mod view;

use std::sync::Arc;

use ehviewer_domain::contracts::{
    ArchiveListPage, GalleryDetailPage, GalleryItemSummary, GalleryRating, GalleryVersionSummary,
};
use ehviewer_effects::port;
use ehviewer_effects::request::Request as Platform;
use ehviewer_screen_rules::gallery_detail::{self as steps, Action};
use tokio::runtime::Handle;

pub use previews::{Item, LoadState};
pub use view::{
    ArchiveLabel, ArchiveRow, Body, CommentsFooter, CommentsPreview, Content, CostLabel, Detail,
    Dialog, Favorite, Loaded, Notice, Rating, UpdateCard, UpdateKind, View,
};
pub(crate) use view::{list, open_reader};

use crate::base::Base;
use crate::env::{
    Details, DownloadEvent, DownloadFeed, Failure, FavoriteChange, FavoriteFeed, Lists, ReadFeed,
    Torrents, Versions,
};
use crate::gallery_actions::{GalleryActions, feed_next};
use crate::gallery_update::{self, GalleryUpdate};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::Slot;
use deliver::read_next;
use previews::{Landed, Previews};
use run::take_cached_comments;
use transfers::Transfer;
use updates::Updating;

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
    Adopted,
    Torrents(Result<Torrents, Failure>),
    Archives(Result<ArchiveListPage, Failure>),
    ArchiveRequested(Result<Option<String>, Failure>),
    ArchiveMetadata(Result<(), Failure>),
}

/// The state and the page count of the gallery's download; `None` without a
/// download.
type Drawn = Option<(ehviewer_domain::download::DownloadState, i32)>;

enum Shown {
    Nothing,
    Listed(Box<GalleryItemSummary>),
    Detail(Arc<GalleryDetailPage>),
}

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
    versions: Arc<dyn Versions>,
    gallery_id: i64,
    token: String,
    url: String,
    link_page: i32,
    /// Whether the screen has the row of its gallery.
    from_row: bool,
    shown: Shown,
    error: Option<Failure>,
    /// The page the effects of the action being run act on.
    staged: Option<Arc<GalleryDetailPage>>,
    staged_rating: Option<GalleryRating>,
    /// The tags a vote sends.
    voting: String,
    /// The stars of the rating being sent.
    stars: f32,
    /// The facts the load was last asked for with: whether a page shows and
    /// whether an error shows.
    asked: Option<(bool, bool)>,
    content_shown: bool,
    previews: Previews,
    base: Base<Message>,
    slots: Slots,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
    picking: Option<Tag>,
    browsing: Option<Tag>,
    transfer: Transfer,
    exporting: bool,
    actions: GalleryActions,
    handle: Handle,
    update: GalleryUpdate,
    /// The newer versions shown: those the page lists, and the newest the
    /// host knows when the page lags behind.
    newer: Vec<GalleryVersionSummary>,
    /// The update the card offers.
    offer: Option<Updating>,
    /// The gallery's download as the manager's events last told it.
    download: Drawn,
    /// The page the reader stopped at.
    read_page: i32,
    page_revision: u64,
}

impl GalleryDetailModel {
    /// The screen of the gallery `gallery_id` with page token `token`, with the
    /// error text and the row it kept across a restart, and its first load.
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
        let (error, row) = restore::kept(saved, gallery_id, token);
        let mut model = Self {
            url: details.url(gallery_id, token),
            details,
            lists: context.env.lists(),
            versions: context.env.versions(),
            gallery_id,
            token: token.to_owned(),
            link_page: 0,
            from_row: row.is_some(),
            shown: row.map_or(Shown::Nothing, Shown::Listed),
            error,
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
            handle: context.env.handle(),
            update: GalleryUpdate::new(context),
            newer: Vec::new(),
            offer: None,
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
        self.from_row = true;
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
            update: self.update.view(),
        }
    }

    /// Moves when the [`tag_groups`](Self::tag_groups) or the
    /// [`comments_preview`](Self::comments_preview) may read differently: a
    /// renderer keeps what it made of them while it stands.
    #[must_use]
    pub const fn page_revision(&self) -> u64 {
        self.page_revision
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

    fn browse(&mut self, url: String) {
        self.browsing = Some(self.base.ask(Platform::OpenUrl(url)));
    }
}

impl Model for GalleryDetailModel {
    fn saved(&self) -> Saved {
        self.keep()
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.base.message() {
            if self.deliver(message) {
                self.base.bump();
            }
        }
        self.pump_updates();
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

    fn gallery_update(&mut self) -> Option<gallery_update::Inputs<'_>> {
        Some(gallery_update::Inputs {
            dialog: &mut self.update,
            actions: &mut self.actions,
        })
    }

    fn on_resume(&mut self) {
        self.read_page = self.details.read_page(self.gallery_id);
        if let Shown::Detail(page) = &mut self.shown {
            take_cached_comments(self.details.as_ref(), page);
        }
        // Versions may have been learned, and downloads changed, above.
        self.refresh_update();
        // The display settings may have changed on the screen above.
        self.page_revision += 1;
        self.base.bump();
    }

    fn on_translations(&mut self) {
        // The page is drawn with the names its tags had.
        self.page_revision += 1;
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
#[cfg(test)]
mod update_tests;
#[cfg(test)]
mod version_tests;
