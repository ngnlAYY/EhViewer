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
//!   host update the rows.
//! - **Search.** The bar follows `ehviewer_screen_rules::search_bar` as a
//!   local search: the recorded searches that start with the text, then the
//!   tags of the last word. A submitted search is recorded unless it is
//!   empty, collapses the bar and applies as the keyword; the list is read
//!   again after every search.
//! - **Deleting.** A swiped row leaves the history and the list is read again;
//!   the clear button asks first (`Dialog::ConfirmClear`). A failed
//!   deletion is a `Notice`.
//! - **Rows.** A tap opens the gallery's detail destination; a long press
//!   opens the gallery action sheet ([`GalleryActions`]).
//!
//! The model keeps the applied keyword across a restart; the list is read
//! again.

mod actions;
mod bar;
mod view;

use std::convert::Infallible;
use std::sync::Arc;

use ehviewer_screen_rules::history::{Effect, State};
use ehviewer_thumbnail::request::Request;

pub use view::{Body, Dialog, EmptyHint, Notice, Pages, Row, View};

use crate::env::{
    Details, Failure, FavoriteChange, FavoriteFeed, Histories, HistoryOptions, HistoryPage,
    ListDisplay, Lists,
};
use crate::gallery_actions::GalleryActions;
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::search_bar::{Bar, Loaded};
use crate::view::Changes;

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
    Suggestions(Loaded<Infallible>),
    Recorded,
}

#[derive(Default)]
struct Slots {
    list: Slot,
    favorites: Slot,
    suggestions: Slot,
    records: Slot,
}

/// The model of the history screen.
pub struct HistoryModel {
    histories: Arc<dyn Histories>,
    details: Arc<dyn Details>,
    lists: Arc<dyn Lists>,
    actions: GalleryActions,
    scope: Scope<Message>,
    slots: Slots,
    changes: Changes,
    commands: Vec<Command>,
    state: State,
    rows: Vec<Row>,
    downloaded: std::collections::HashSet<i64>,
    total: i32,
    next: Option<i32>,
    refreshing: bool,
    appending: bool,
    failure: Option<Failure>,
    bar: Bar<Infallible>,
    search_text: String,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
}

impl HistoryModel {
    /// The screen, with the keyword `saved` kept.
    #[must_use]
    pub fn new(context: &Context, saved: Option<&Saved>) -> Self {
        let details = context.env.details();
        let mut model = Self {
            histories: context.env.histories(),
            lists: context.env.lists(),
            actions: GalleryActions::new(context),
            scope: Scope::new(context.env.handle()),
            slots: Slots::default(),
            changes: context.changes.clone(),
            commands: Vec::new(),
            state: match saved {
                Some(Saved::History(state)) => state.clone(),
                _ => State::new(),
            },
            rows: Vec::new(),
            downloaded: std::collections::HashSet::new(),
            total: 0,
            next: None,
            refreshing: false,
            appending: false,
            failure: None,
            bar: Bar::new(bar::LOCAL_SEARCH, context.env.searches()),
            search_text: String::new(),
            dialog: None,
            notice: None,
            details,
        };
        let feed = model.details.favorites();
        model
            .scope
            .spawn(&model.slots.favorites, actions::feed_next(feed));
        model.refresh(INITIAL_LOAD);
        model
    }

    /// What the screen shows.
    #[must_use]
    pub fn view(&self) -> View {
        self.build_view(true)
    }

    /// Screen metadata without cloning `rows` (callers read [`Self::rows`]).
    #[must_use]
    pub fn meta_view(&self) -> View {
        self.build_view(false)
    }

    fn build_view(&self, include_rows: bool) -> View {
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
            rows: if include_rows {
                self.rows.clone()
            } else {
                Vec::new()
            },
            keyword: domain.search,
            loading_more: self.appending,
            search_bar: self.bar_view(),
            drawer_swipe: !self.bar.expanded(),
            search_text: self.search_text.clone(),
            animate_items: self.histories.options().animate_items,
            dialog: self.dialog.clone(),
            notice: self.notice.clone(),
            actions: self.actions.view(),
        }
    }

    /// The loaded history rows, newest first.
    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The search bar view without cloning the history rows.
    #[must_use]
    pub fn search_view(&self) -> crate::search_bar::SearchBar {
        self.bar_view()
    }

    /// Cached download membership for `gallery_id`.
    #[must_use]
    pub fn downloaded_cached(&self, gallery_id: i64) -> bool {
        self.downloaded.contains(&gallery_id)
    }

    fn refresh_row_meta(&mut self, refresh_reads: bool) {
        let gids: Vec<i64> = self.rows.iter().map(|row| row.gallery.gallery_id).collect();
        self.downloaded = self.details.has_downloads(&gids);
        if refresh_reads {
            let options = self.histories.options();
            let pages = if options.show_pages && options.show_progress {
                self.details.read_pages(&gids)
            } else {
                std::collections::HashMap::new()
            };
            for row in &mut self.rows {
                if let Some(row_pages) = &mut row.pages {
                    row_pages.read = if options.show_progress {
                        pages
                            .get(&row.gallery.gallery_id)
                            .copied()
                            .filter(|&page| page > 0)
                            .map(|page| page + 1)
                    } else {
                        None
                    };
                }
            }
        }
    }

    /// The stored display settings of the lists, which the rows follow.
    #[must_use]
    pub fn display(&self) -> ListDisplay {
        self.lists.display()
    }

    /// Whether gallery `gallery_id` is in the download list.
    #[must_use]
    pub fn downloaded(&self, gallery_id: i64) -> bool {
        self.actions.is_downloaded(gallery_id)
    }

    /// The gallery action sheet a long press opens.
    pub fn actions_mut(&mut self) -> &mut GalleryActions {
        &mut self.actions
    }

    /// Closes the dialog.
    pub fn dismiss(&mut self) {
        self.dialog = None;
        self.changes.bump();
    }

    /// Forgets the message shown.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.changes.bump();
    }

    /// Reads `size` galleries from the start of the list.
    fn refresh(&mut self, size: i32) {
        self.refreshing = true;
        self.appending = false;
        self.failure = None;
        let histories = Arc::clone(&self.histories);
        let keyword = self.state.view().search;
        self.scope.spawn(&self.slots.list, async move {
            Message::Page {
                append: false,
                result: histories.first(keyword, size).await,
            }
        });
    }

    /// The row of `gallery` as the settings show it.
    fn row(
        gallery: ehviewer_domain::contracts::GalleryItemSummary,
        options: HistoryOptions,
        categories: &[String],
        ex_hentai: bool,
        reads: &std::collections::HashMap<i64, i32>,
    ) -> Row {
        let mut gallery = gallery;
        gallery.favorite_name = usize::try_from(gallery.favorite_slot)
            .ok()
            .and_then(|slot| categories.get(slot))
            .cloned();
        let pages = (options.show_pages && gallery.page_count != 0).then(|| Pages {
            total: gallery.page_count,
            read: if options.show_progress {
                reads
                    .get(&gallery.gallery_id)
                    .copied()
                    .filter(|&page| page > 0)
                    .map(|page| page + 1)
            } else {
                None
            },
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
            Message::Suggestions(loaded) => self.suggestions_loaded(loaded),
            Message::Recorded => {}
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
                    std::collections::HashMap::new()
                };
                let rows: Vec<Row> = page
                    .galleries
                    .into_iter()
                    .map(|gallery| Self::row(gallery, options, &categories, ex_hentai, &reads))
                    .collect();
                if append {
                    self.rows.extend(rows);
                } else {
                    self.rows = rows;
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
                self.total = 0;
                self.next = None;
                self.refreshing = false;
                self.failure = Some(failure);
            }
        }
    }

    fn favorite(&mut self, feed: Box<dyn FavoriteFeed>, change: Option<FavoriteChange>) {
        let Some(change) = change else { return };
        for row in &mut self.rows {
            if row.gallery.gallery_id == change.gallery_id {
                row.gallery.favorite_slot = change.slot;
                row.gallery.favorite_name.clone_from(&change.name);
                row.gallery.favorite_note.clone_from(&change.note);
            }
        }
        self.scope
            .spawn(&self.slots.favorites, actions::feed_next(feed));
    }
}

impl Model for HistoryModel {
    fn saved(&self) -> Saved {
        Saved::History(self.state.clone())
    }

    fn drawer_wanted(&self) -> bool {
        !self.bar.expanded()
    }

    fn handles_back(&self) -> bool {
        self.bar.expanded()
    }

    fn back(&mut self) -> bool {
        if self.bar.expanded() {
            self.set_search_bar_expanded(false);
            true
        } else {
            false
        }
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            self.deliver(message);
            self.changes.bump();
        }
        let mut commands = std::mem::take(&mut self.commands);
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
                    self.scope.spawn(&Slot::default(), async move {
                        Message::Written(histories.clear().await)
                    });
                }
                Effect::DeleteGallery => {
                    if let Some(gallery_id) = target {
                        let histories = Arc::clone(&self.histories);
                        self.scope.spawn(&Slot::default(), async move {
                            Message::Written(histories.delete(gallery_id).await)
                        });
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod bar_tests;
#[cfg(test)]
mod tests;
