//! Fakes of the host for the tests of the screen models: a platform that
//! records its requests and scripted session operations whose answers a test
//! releases one by one.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use ehviewer_effects::event::{Events, channel};
use ehviewer_effects::port::Effects;
use ehviewer_effects::recorder::Recorder;
use ehviewer_locks::Locked;
use ehviewer_signin::web_page::{Area, Settings};
use tokio::runtime::Handle;
use tokio::sync::oneshot;

use ehviewer_domain::contracts::{GalleryItemSummary, GalleryPage};

mod comments;
mod configuration;
mod details;
mod downloads;
mod favorites;
mod filters;
mod history;
mod libraries;
mod lists;
mod readers;
mod searches;
mod transfers;

pub(crate) use comments::{ScriptedComments, comment};
pub(crate) use configuration::{
    Call as ConfigCall, ScriptedConfiguration, offer, page as favorites_page,
};
pub(crate) use details::{ScriptedDetails, detail_page, previews};
pub(crate) use downloads::{Call as DownloadCall, ScriptedDownloads, item as download_item};
pub(crate) use favorites::{Call as FavoriteCall, ScriptedFavorites, cloud_page};
pub(crate) use filters::{Call as FilterCall, ScriptedFilters};
pub(crate) use history::{Call as HistoryCall, ScriptedHistories};
pub(crate) use libraries::ScriptedLibraries;
pub(crate) use lists::ScriptedLists;
pub(crate) use readers::{PASSWORD, Pages, ScriptedReaders, decoded, loader, locked, opened};
pub(crate) use searches::{ScriptedSearches, Wrote, quick_search};
pub(crate) use transfers::{ScriptedTransfers, archive, archives, torrent};

use crate::env::{
    Account, Comments, Configuration, Cookies, Details, Downloads, Env, Failure, Favorites,
    Filters, Handoff, Histories, Libraries, Lists, Readers, Searches, Sink, Surface, Transfers,
    Usage, WebPage, WebPages, Work,
};

/// Lets every task that is ready run.
pub(crate) async fn settle() {
    for _ in 0..16 {
        tokio::task::yield_now().await;
    }
}

/// The answers a test will give, in the order the operation is called.
pub(crate) struct Queue<T>(Mutex<VecDeque<oneshot::Receiver<T>>>);

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<T> Queue<T> {
    /// Expects one call; the call finishes when the returned sender sends.
    pub(crate) fn expect(&self) -> oneshot::Sender<T> {
        let (sender, receiver) = oneshot::channel();
        self.0.locked().push_back(receiver);
        sender
    }

    pub(crate) fn next(&self) -> oneshot::Receiver<T> {
        self.0.locked().pop_front().expect("an expected call")
    }
}

/// One call of the account, as the models made it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Call {
    SignIn(String, String),
    Guest,
    Begin,
    Complete,
    DesktopOff,
    Limits,
    Reset,
}

type Calls = Arc<Mutex<Vec<Call>>>;

/// An account whose answers the test gives.
#[derive(Default)]
pub(crate) struct Scripted {
    calls: Calls,
    pub sign_in: Queue<Result<bool, Failure>>,
    pub guest: Queue<Result<(), Failure>>,
    pub begin: Queue<Result<Box<dyn Handoff>, Failure>>,
    pub desktop_off: Mutex<Option<Failure>>,
    pub limits: Queue<Result<Usage, Failure>>,
    pub resets: Queue<Result<(), Failure>>,
    pub avatar: Mutex<Option<String>>,
    completions: Arc<Queue<Result<bool, Failure>>>,
}

impl Scripted {
    pub(crate) fn calls(&self) -> Vec<Call> {
        self.calls.locked().clone()
    }

    /// A handoff whose completion the test answers through the returned
    /// sender.
    pub(crate) fn handoff(&self) -> (Box<dyn Handoff>, oneshot::Sender<Result<bool, Failure>>) {
        (
            Box::new(Pending {
                calls: Arc::clone(&self.calls),
                completions: Arc::clone(&self.completions),
            }),
            self.completions.expect(),
        )
    }
}

struct Pending {
    calls: Calls,
    completions: Arc<Queue<Result<bool, Failure>>>,
}

impl Handoff for Pending {
    fn complete(self: Box<Self>) -> Work<Result<bool, Failure>> {
        self.calls.locked().push(Call::Complete);
        let answer = self.completions.next();
        Box::pin(async move { answer.await.expect("an answer") })
    }
}

impl Account for Scripted {
    fn sign_in(&self, username: String, password: String) -> Work<Result<bool, Failure>> {
        self.calls.locked().push(Call::SignIn(username, password));
        let answer = self.sign_in.next();
        Box::pin(async move { answer.await.expect("an answer") })
    }

    fn enter_guest(&self) -> Work<Result<(), Failure>> {
        self.calls.locked().push(Call::Guest);
        let answer = self.guest.next();
        Box::pin(async move { answer.await.expect("an answer") })
    }

    fn begin_web_sign_in(&self) -> Work<Result<Box<dyn Handoff>, Failure>> {
        self.calls.locked().push(Call::Begin);
        let answer = self.begin.next();
        Box::pin(async move { answer.await.expect("an answer") })
    }

    fn disable_desktop_site(&self) -> Result<(), Failure> {
        self.calls.locked().push(Call::DesktopOff);
        self.desktop_off.locked().clone().map_or(Ok(()), Err)
    }

    fn avatar(&self) -> Option<String> {
        self.avatar.locked().clone()
    }

    fn image_limits(&self) -> Work<Result<Usage, Failure>> {
        self.calls.locked().push(Call::Limits);
        let answer = self.limits.next();
        Box::pin(async move { answer.await.expect("an answer") })
    }

    fn reset_image_limits(&self) -> Work<Result<(), Failure>> {
        self.calls.locked().push(Call::Reset);
        let answer = self.resets.next();
        Box::pin(async move { answer.await.expect("an answer") })
    }
}

/// A gallery as a list shows it.
pub(crate) fn gallery(gid: i64) -> GalleryItemSummary {
    GalleryItemSummary {
        gallery_id: gid,
        title: format!("gallery {gid}"),
        token: format!("token{gid}"),
        title_japanese: None,
        thumbnail_key: format!("key{gid}"),
        category: 2,
        posted: "2026-01-01 00:00".to_owned(),
        uploader: Some("uploader".to_owned()),
        disowned: false,
        rating: 4.5,
        rated: false,
        tags: Vec::new(),
        page_count: 10,
        thumbnail_width: 200,
        thumbnail_height: 280,
        language: None,
        favorite_slot: -2,
        favorite_name: None,
        favorite_note: None,
    }
}

/// A page of the galleries `gids` with the cursors around it.
pub(crate) fn page(
    gids: std::ops::Range<i64>,
    previous: Option<&str>,
    next: Option<&str>,
) -> GalleryPage {
    GalleryPage {
        previous: previous.map(str::to_owned),
        next: next.map(str::to_owned),
        items: gids.map(gallery).collect(),
    }
}

/// What the page's surface was asked to do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Surfaced {
    Show(Area, String),
    Place(Area),
    GoBack,
    Load(String),
    Remove,
}

/// What the cookie store holds, which a test changes.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Facts {
    pub cloudflare_bypassed: bool,
    pub signed_in: bool,
    pub flushes: u32,
}

/// The `WebView` of the sign-in page: its surface log, its cookie facts and
/// the sink the page's events go to.
#[derive(Default)]
pub(crate) struct Page {
    pub surface: Arc<Mutex<Vec<Surfaced>>>,
    pub cookies: Arc<Mutex<Facts>>,
    pub sink: Mutex<Option<Sink>>,
}

impl Page {
    pub(crate) fn send(&self, event: ehviewer_signin::web_page::Event) {
        let sink = self.sink.locked().clone().expect("an open page");
        sink(event);
    }

    pub(crate) fn surfaced(&self) -> Vec<Surfaced> {
        self.surface.locked().clone()
    }
}

struct FakeSurface(Arc<Mutex<Vec<Surfaced>>>);

impl Surface for FakeSurface {
    fn show(&mut self, area: Area, _settings: &Settings, url: &str) {
        self.0.locked().push(Surfaced::Show(area, url.to_owned()));
    }

    fn place(&mut self, area: Area) {
        self.0.locked().push(Surfaced::Place(area));
    }

    fn go_back(&mut self) {
        self.0.locked().push(Surfaced::GoBack);
    }

    fn load_url(&mut self, url: &str) {
        self.0.locked().push(Surfaced::Load(url.to_owned()));
    }

    fn remove(&mut self) {
        self.0.locked().push(Surfaced::Remove);
    }
}

struct FakeCookies(Arc<Mutex<Facts>>);

impl Cookies for FakeCookies {
    fn cloudflare_bypassed(&self) -> bool {
        self.0.locked().cloudflare_bypassed
    }

    fn signed_in(&self) -> bool {
        self.0.locked().signed_in
    }

    fn flush(&self) {
        self.0.locked().flushes += 1;
    }
}

impl WebPages for Page {
    fn open(&self, events: Sink) -> Option<WebPage> {
        *self.sink.locked() = Some(events);
        Some(WebPage {
            surface: Box::new(FakeSurface(Arc::clone(&self.surface))),
            cookies: Box::new(FakeCookies(Arc::clone(&self.cookies))),
            settings: Settings::new("141.0.0.0"),
        })
    }
}

/// The host: the recording platform, the scripted account and, when the
/// platform has one, the sign-in page.
pub(crate) struct Host {
    pub effects: Arc<Recorder>,
    events: Mutex<Option<Events>>,
    pub account: Arc<Scripted>,
    pub lists: Arc<ScriptedLists>,
    pub searches: Arc<ScriptedSearches>,
    pub details: Arc<ScriptedDetails>,
    pub comments: Arc<ScriptedComments>,
    pub transfers: Arc<ScriptedTransfers>,
    pub readers: Arc<ScriptedReaders>,
    pub downloads: Arc<ScriptedDownloads>,
    pub favorites: Arc<ScriptedFavorites>,
    pub history: Arc<ScriptedHistories>,
    pub configuration: Arc<ScriptedConfiguration>,
    pub filters: Arc<ScriptedFilters>,
    pub libraries: Arc<ScriptedLibraries>,
    /// The platform's side of the answers, for a test that answers a request.
    pub sink: ehviewer_effects::event::Sink,
    pub page: Option<Arc<Page>>,
}

impl Host {
    /// A host without a `WebView`.
    pub(crate) fn new() -> Arc<Self> {
        Self::build(None)
    }

    /// A host with a `WebView`.
    pub(crate) fn with_page() -> Arc<Self> {
        Self::build(Some(Arc::default()))
    }

    fn build(page: Option<Arc<Page>>) -> Arc<Self> {
        let (sink, events) = channel();
        Arc::new(Self {
            effects: Arc::new(Recorder::new(sink.clone())),
            events: Mutex::new(Some(events)),
            account: Arc::default(),
            lists: Arc::default(),
            searches: Arc::default(),
            details: Arc::default(),
            comments: Arc::default(),
            transfers: Arc::default(),
            readers: Arc::default(),
            downloads: Arc::default(),
            favorites: Arc::default(),
            history: Arc::default(),
            configuration: Arc::default(),
            filters: Arc::default(),
            libraries: Arc::default(),
            sink,
            page,
        })
    }

    /// The answers of the platform, once.
    pub(crate) fn take_events(&self) -> Events {
        self.events
            .locked()
            .take()
            .expect("the events are taken once")
    }
}

impl Env for Host {
    fn handle(&self) -> Handle {
        Handle::current()
    }

    fn effects(&self) -> Arc<dyn Effects> {
        self.effects.clone()
    }

    fn copy_notice(&self) -> Option<String> {
        None
    }

    fn account(&self) -> Arc<dyn Account> {
        self.account.clone()
    }

    fn lists(&self) -> Arc<dyn Lists> {
        self.lists.clone()
    }

    fn searches(&self) -> Arc<dyn Searches> {
        self.searches.clone()
    }

    fn details(&self) -> Arc<dyn Details> {
        self.details.clone()
    }

    fn comments(&self) -> Arc<dyn Comments> {
        self.comments.clone()
    }

    fn transfers(&self) -> Arc<dyn Transfers> {
        self.transfers.clone()
    }

    fn readers(&self) -> Arc<dyn Readers> {
        self.readers.clone()
    }

    fn downloads(&self) -> Arc<dyn Downloads> {
        self.downloads.clone()
    }

    fn favorites(&self) -> Arc<dyn Favorites> {
        self.favorites.clone()
    }

    fn histories(&self) -> Arc<dyn Histories> {
        self.history.clone()
    }

    fn configuration(&self) -> Arc<dyn Configuration> {
        self.configuration.clone()
    }

    fn filters(&self) -> Arc<dyn Filters> {
        self.filters.clone()
    }

    fn libraries(&self) -> Arc<dyn Libraries> {
        self.libraries.clone()
    }

    fn web_pages(&self) -> Option<Arc<dyn WebPages>> {
        self.page
            .as_ref()
            .map(|page| Arc::clone(page) as Arc<dyn WebPages>)
    }
}
