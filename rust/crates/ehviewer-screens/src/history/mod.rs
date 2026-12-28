//! The history screen's model.
//!
//! [`HistoryModel`] shows the galleries the user visited, newest first, over
//! [`Histories`]: the whole history, or the galleries whose title matches the
//! applied keyword. What a search, the clear button, the clearing and a swipe
//! do is decided by `ehviewer_screen_rules::history`; the model keeps the
//! rows and runs its effects.
//!
//! - **List.** The first page holds [`INITIAL_LOAD`] galleries and each
//!   later page [`PAGE_SIZE`]; `row_shown` reads the next page when a row
//!   within [`PREFETCH_DISTANCE`] of the end is shown. One read is in flight at
//!   a time and a refresh supersedes it. A row holds the gallery with the name
//!   of its favorite category, its cover request and, when the settings show
//!   them, its page count and how far it was read. Favorite changes of the
//!   host update the rows. A visit recorded since the last read makes the list
//!   read again when the screen resumes, keeping its length.
//! - **Search.** The bar follows `ehviewer_screen_rules::search_bar` as a
//!   local search: the recorded searches that start with the text, then the
//!   tags of the last word. A submitted search is recorded unless it is
//!   empty, collapses the bar and applies as the keyword; the list is read
//!   again after every search.
//! - **Newer versions.** [`HistoryModel::has_newer`] says which rows have a
//!   newer version; the screen reads that with each page, when it resumes and
//!   on every step of a check. [`HistoryModel::check_versions`] checks every
//!   gallery of the history, loaded or not (`crate::version_check`).
//! - **Deleting.** A swiped row leaves the history and the list is read again;
//!   the clear button asks first (`Dialog::ConfirmClear`). A failed deletion
//!   or clearing is a `Notice`.
//! - **Rows.** A tap opens the gallery's detail destination; a long press
//!   opens the gallery action sheet ([`GalleryActions`]).
//!
//! The model keeps the applied keyword across a restart; the list is read
//! again.

mod actions;
mod bar;
mod view;

use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::sync::Arc;

use ehviewer_screen_rules::history::{Effect, State};
use ehviewer_thumbnail::request::Request;

pub use view::{Body, Dialog, EmptyHint, Notice, Pages, Row, View};

use crate::base::Base;
use crate::env::{
    CheckScope, Details, Failure, FavoriteChange, FavoriteFeed, Histories, HistoryOptions,
    HistoryPage, ListDisplay, Lists, Versions,
};
use crate::gallery_actions::{GalleryActions, apply_favorite, feed_next};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::Slot;
use crate::search_bar::{Answered, Bar, BarHost, Searching};
use crate::version_check::{Update, VersionCheck};
use crate::view::RowChanges;

/// How many galleries the first page of a list holds.
pub const INITIAL_LOAD: i32 = 60;

/// How many galleries each later page holds.
pub const PAGE_SIZE: i32 = 20;

/// How near the end a shown row makes the next page load.
pub const PREFETCH_DISTANCE: usize = 20;

enum Message {
    Page {
        append: bool,
        result: Result<HistoryPage, Failure>,
    },
    Written(Result<(), Failure>),
    Favorite(Box<dyn FavoriteFeed>, Option<FavoriteChange>),
    Bar(Answered<Infallible>),
}

#[derive(Default)]
struct Slots {
    list: Slot,
    favorites: Slot,
}

/// The model of the history screen.
pub struct HistoryModel {
    histories: Arc<dyn Histories>,
    details: Arc<dyn Details>,
    lists: Arc<dyn Lists>,
    actions: GalleryActions,
    versions: Arc<dyn Versions>,
    check: VersionCheck,
    base: Base<Message>,
    slots: Slots,
    state: State,
    rows: Vec<Row>,
    changes: RowChanges,
    /// The display settings the rows were last read with.
    shown: ListDisplay,
    /// The visits that were stored when the list was last read from the start.
    seen: u64,
    downloaded: HashSet<i64>,
    /// The loaded galleries known to have a newer version.
    newer: HashSet<i64>,
    total: i32,
    next: Option<i32>,
    refreshing: bool,
    appending: bool,
    failure: Option<Failure>,
    bar: BarHost<Infallible>,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
}

impl HistoryModel {
    /// The screen, with the keyword `saved` kept.
    #[must_use]
    pub fn new(context: &Context, saved: Option<&Saved>) -> Self {
        let details = context.env.details();
        let lists = context.env.lists();
        let mut model = Self {
            histories: context.env.histories(),
            shown: lists.display(),
            lists,
            actions: GalleryActions::new(context),
            versions: context.env.versions(),
            check: VersionCheck::new(context),
            base: Base::new(context),
            slots: Slots::default(),
            state: match saved {
                Some(Saved::History(state)) => state.clone(),
                _ => State::new(),
            },
            rows: Vec::new(),
            changes: RowChanges::default(),
            seen: 0,
            downloaded: HashSet::new(),
            newer: HashSet::new(),
            total: 0,
            next: None,
            refreshing: false,
            appending: false,
            failure: None,
            bar: BarHost::new(
                Bar::new(bar::LOCAL_SEARCH, context.env.searches()),
                String::new(),
            ),
            dialog: None,
            notice: None,
            details,
        };
        let feed = model.details.favorites();
        model
            .base
            .spawn(&model.slots.favorites, feed_next(feed, Message::Favorite));
        model.refresh(INITIAL_LOAD);
        model
    }

    /// What the screen shows, apart from the rows.
    #[must_use]
    pub fn view(&self) -> View {
        let domain = self.state.view();
        let body = if let Some(failure) = &self.failure {
            Body::Failed(failure.clone())
        } else if !self.rows.is_empty() {
            Body::Rows
        } else if self.refreshing {
            Body::Loading
        } else {
            Body::Empty(domain.empty_hint)
        };
        View {
            body,
            keyword: domain.search,
            loading_more: self.appending,
            search_bar: self.bar_view(),
            search_text: self.bar.text.clone(),
            dialog: self.dialog.clone(),
            check: self.check.progress(),
            notice: self.notice.clone(),
            actions: self.actions.view(),
        }
    }

    /// The loaded history rows, newest first.
    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Which rows changed.
    #[must_use]
    pub const fn row_changes(&self) -> &RowChanges {
        &self.changes
    }

    /// Reads again what the rows show of the host and marks the rows that
    /// read differently.
    fn refresh_row_meta(&mut self, refresh_reads: bool) {
        let gids: Vec<i64> = self.rows.iter().map(|row| row.gallery.gallery_id).collect();
        let downloaded = self.details.has_downloads(&gids);
        let before = std::mem::replace(&mut self.downloaded, downloaded);
        let options = self.histories.options();
        let pages = if refresh_reads && options.show_pages && options.show_progress {
            self.details.read_pages(&gids)
        } else {
            HashMap::new()
        };
        for (index, row) in self.rows.iter_mut().enumerate() {
            let gallery_id = row.gallery.gallery_id;
            let mut changed = before.contains(&gallery_id) != self.downloaded.contains(&gallery_id);
            let page_count = row.gallery.page_count;
            let shown = (options.show_pages && page_count != 0).then(|| Pages {
                total: page_count,
                read: if refresh_reads {
                    read_page(options, &pages, gallery_id)
                } else {
                    row.pages.and_then(|pages| pages.read)
                },
            });
            changed |= row.pages != shown;
            row.pages = shown;
            if changed {
                self.changes.changed(index);
            }
        }
        let display = self.lists.display();
        if display != self.shown {
            self.shown = display;
            self.changes.changed_all();
        }
        self.refresh_newer();
    }

    /// Reads which loaded galleries have a newer version and marks the rows
    /// whose answer flipped.
    fn refresh_newer(&mut self) {
        let gids: Vec<i64> = self.rows.iter().map(|row| row.gallery.gallery_id).collect();
        let before = std::mem::replace(
            &mut self.newer,
            self.versions.newer(&gids).into_keys().collect(),
        );
        for (index, gallery_id) in gids.iter().enumerate() {
            if before.contains(gallery_id) != self.newer.contains(gallery_id) {
                self.changes.changed(index);
            }
        }
    }

    /// Whether the gallery of a loaded row has a newer version.
    #[must_use]
    pub fn has_newer(&self, gallery_id: i64) -> bool {
        self.newer.contains(&gallery_id)
    }

    /// Checks every gallery of the history for newer versions, unless a check
    /// runs.
    pub fn check_versions(&mut self) {
        self.check.start(CheckScope::History);
    }

    /// Stops the check for newer versions.
    pub fn cancel_version_check(&mut self) {
        self.check.cancel();
        self.base.bump();
    }

    /// The stored display settings of the lists, which the rows follow.
    #[must_use]
    pub fn display(&self) -> ListDisplay {
        self.lists.display()
    }

    /// Whether the gallery of a loaded row is in the download list.
    #[must_use]
    pub fn downloaded(&self, gallery_id: i64) -> bool {
        self.downloaded.contains(&gallery_id)
    }

    /// Forgets the message shown.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.base.bump();
    }

    fn refresh(&mut self, size: i32) {
        self.refreshing = true;
        self.appending = false;
        self.failure = None;
        self.seen = self.histories.generation();
        let histories = Arc::clone(&self.histories);
        let keyword = self.state.view().search;
        self.base.spawn(&self.slots.list, async move {
            Message::Page {
                append: false,
                result: histories.first(keyword, size).await,
            }
        });
    }

    fn row(
        gallery: ehviewer_domain::contracts::GalleryItemSummary,
        options: HistoryOptions,
        categories: &[String],
        ex_hentai: bool,
        reads: &HashMap<i64, i32>,
    ) -> Row {
        let mut gallery = gallery;
        gallery.favorite_name = usize::try_from(gallery.favorite_slot)
            .ok()
            .and_then(|slot| categories.get(slot))
            .cloned();
        let pages = (options.show_pages && gallery.page_count != 0).then(|| Pages {
            total: gallery.page_count,
            read: read_page(options, reads, gallery.gallery_id),
        });
        Row {
            thumbnail: Request::gallery(&gallery.thumbnail_key, ex_hentai, None),
            gallery,
            pages,
        }
    }

    fn deliver(&mut self, message: Message) {
        match message {
            Message::Page { append, result } => self.page(append, result),
            Message::Written(Ok(())) => {
                let shown = i32::try_from(self.rows.len()).unwrap_or(i32::MAX);
                self.refresh(INITIAL_LOAD.max(shown));
            }
            Message::Written(Err(failure)) => self.notice = Some(Notice::Failed(failure)),
            Message::Favorite(feed, change) => self.favorite(feed, change),
            Message::Bar(Answered::Suggestions(loaded)) => self.suggestions_loaded(loaded),
            Message::Bar(Answered::Written) => {}
        }
    }

    fn page(&mut self, append: bool, result: Result<HistoryPage, Failure>) {
        match result {
            Ok(page) => {
                let options = self.histories.options();
                let categories = self.details.favorite_categories();
                let ex_hentai = self.lists.ex_hentai();
                let gids: Vec<i64> = page.galleries.iter().map(|g| g.gallery_id).collect();
                let reads = if options.show_pages && options.show_progress {
                    self.details.read_pages(&gids)
                } else {
                    HashMap::new()
                };
                let rows: Vec<Row> = page
                    .galleries
                    .into_iter()
                    .map(|gallery| Self::row(gallery, options, &categories, ex_hentai, &reads))
                    .collect();
                if append {
                    self.rows.extend(rows);
                    self.changes.grown(self.rows.len());
                } else {
                    self.rows = rows;
                    self.changes.replaced(self.rows.len());
                }
                self.refresh_row_meta(false);
                self.total = page.total;
                self.next = page.next;
                self.refreshing = false;
                self.appending = false;
            }
            Err(failure) if append => {
                self.appending = false;
                self.notice = Some(Notice::Failed(failure));
            }
            Err(failure) => {
                self.rows.clear();
                self.changes.replaced(0);
                self.total = 0;
                self.next = None;
                self.refreshing = false;
                self.failure = Some(failure);
            }
        }
    }

    fn favorite(&mut self, feed: Box<dyn FavoriteFeed>, change: Option<FavoriteChange>) {
        let Some(change) = change else { return };
        for (index, row) in self.rows.iter_mut().enumerate() {
            if apply_favorite(&mut row.gallery, &change) {
                self.changes.changed(index);
            }
        }
        self.base
            .spawn(&self.slots.favorites, feed_next(feed, Message::Favorite));
    }
}

impl Model for HistoryModel {
    fn saved(&self) -> Saved {
        Saved::History(self.state.clone())
    }

    fn actions(&mut self) -> Option<&mut GalleryActions> {
        Some(&mut self.actions)
    }

    fn search(&mut self) -> Option<&mut dyn Searching> {
        Some(self)
    }

    fn drawer_wanted(&self) -> bool {
        !self.bar.bar.expanded()
    }

    fn handles_back(&self) -> bool {
        self.bar.bar.expanded()
    }

    fn back(&mut self) -> bool {
        if self.bar.bar.expanded() {
            self.set_search_expanded(false);
            true
        } else {
            false
        }
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.base.message() {
            self.deliver(message);
            self.base.bump();
        }
        if let Some(update) = self.check.pump() {
            self.refresh_newer();
            if let Update::Over(outcome) = update {
                self.notice = Some(Notice::VersionCheck(outcome));
            }
            self.base.bump();
        }
        let mut commands = self.base.take_commands();
        commands.extend(self.actions.pump());
        if self.actions.take_downloads_changed() {
            self.refresh_row_meta(false);
        }
        commands
    }

    fn answered(&mut self, tag: Tag, answer: Answer) {
        self.actions.answered(tag, &answer);
    }

    fn on_resume(&mut self) {
        self.refresh_row_meta(true);
        if self.histories.generation() != self.seen {
            let shown = i32::try_from(self.rows.len()).unwrap_or(i32::MAX);
            self.refresh(INITIAL_LOAD.max(shown));
            self.base.bump();
        }
    }
}

impl HistoryModel {
    /// Runs the effects the domain asked for; `target` is the gallery a swipe
    /// named.
    fn run(&mut self, effects: Vec<Effect>, target: Option<i64>) {
        for effect in effects {
            match effect {
                Effect::RefreshList => self.refresh(INITIAL_LOAD),
                Effect::ConfirmClear => self.dialog = Some(Dialog::ConfirmClear),
                Effect::ClearHistory => {
                    let histories = Arc::clone(&self.histories);
                    self.base
                        .detach(async move { Message::Written(histories.clear().await) });
                }
                Effect::DeleteGallery => {
                    if let Some(gallery_id) = target {
                        let histories = Arc::clone(&self.histories);
                        self.base.detach(async move {
                            Message::Written(histories.delete(gallery_id).await)
                        });
                    }
                }
            }
        }
    }
}

fn read_page(options: HistoryOptions, reads: &HashMap<i64, i32>, gallery_id: i64) -> Option<i32> {
    reads
        .get(&gallery_id)
        .copied()
        .filter(|&page| options.show_progress && page > 0)
        .map(|page| page + 1)
}

#[cfg(test)]
mod bar_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod version_tests;
