//! The gallery list screen's model: the home list, the subscriptions, What's
//! hot, the toplists and every list a link or a search opens.
//!
//! [`GalleryListModel`] holds the list's query (the navigator's
//! [`Query`]), the pages it loaded and their load
//! states, and runs the steps the domain decides: the query's actions
//! (`ehviewer_domain::screen::gallery_list`), the kind of each page load
//! (`list_paging`), the pull to refresh (`list_pull`). Requests run in the
//! entry's [`Scope`] on one [`Slot`], so a reload
//! supersedes the load in flight and a screen that left the stack gets no
//! answer.
//!
//! - **Paging.** The first load and every reload read the query as it is. A
//!   load before or after the pages starts when [`item_shown`](GalleryListModel::item_shown)
//!   reports an item within [`PREFETCH_DISTANCE`] of the edge; one load runs
//!   at a time. A toplist is paged by number and its neighbours are the
//!   toplist's adjacent pages; any other list follows the cursors of the page
//!   it loaded.
//! - **Query steps.** The search, a picked toplist, the action buttons, the
//!   page and date dialogs and the pull change the query and reload.
//!   [`submit_page`](GalleryListModel::submit_page) keeps the page dialog open
//!   with its [`PageRejection`] until the input is one of the toplist's pages.
//! - **Long press.** [`long_pressed`](GalleryListModel::long_pressed) opens the
//!   gallery action sheet ([`GalleryActions`]); the host's favorite changes
//!   update the loaded rows.
//! - **View.** [`View`] carries the title, the search field, the load states
//!   as [`Body`] and [`Footer`], the action buttons, the dialog and the toplist
//!   side sheet; the rows are [`rows`](GalleryListModel::rows), each with its
//!   thumbnail request.
//!
//! The model keeps the query and the search field's text across a restart
//! ([`ListSaved`]); the loaded pages are read again.

mod bar;
mod display;
mod favorites;
mod filter;
mod load;
mod paging;
mod query;
mod quick;
mod run;
mod search;
mod title;
mod view;

use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::catalog_state::Neighbors;
use ehviewer_domain::contracts::GalleryPage;
use ehviewer_domain::screen::gallery_list::{self as steps, Effect};
use ehviewer_domain::screen::list_paging::Load;
use ehviewer_domain::screen::list_pull::{self, Action as PullAction, Effect as Pull};
use ehviewer_domain::screen::shell::destination::Destination;
use ehviewer_thumbnail::prefetch::{DETAIL_LIST_DISTANCE, THUMB_LIST_DISTANCE, around};
use ehviewer_thumbnail::request::Request;

pub use paging::{LoadRequest, LoadState, PAGE_SIZE, PREFETCH_DISTANCE, Page, Paging};
pub use view::{
    AdvancedFlag, Body, CategoryChip, Dialog, Fab, FabBar, Footer, Mode, NameRejection, Notice,
    PageRangeError, PageRejection, QuickRow, QuickSheet, Row, SearchBar, SearchFilter, SearchHint,
    Suggestion, SuggestionKind, Title, ToplistEntry, View,
};

use crate::env::{FavoriteChange, FavoriteFeed, Lists, LoadError};
use crate::gallery_actions::GalleryActions;
use crate::navigator::{Answer, Command, Context, Model, Query, Saved, Tag, Target};
use crate::scope::{Scope, Slot};
use crate::view::Changes;
use search::{Search, SearchMessage};

/// How long the search bar takes to close; a search that opens another list
/// waits for it.
pub const SEARCH_BAR_CLOSE: Duration = Duration::from_millis(300);

/// The toplists of the side sheet, by keyword.
const TOPLISTS: [&str; 4] = ["11", "12", "13", "15"];

/// What the model keeps of a list across a restart.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListSaved {
    /// The list's query, with the cursors of the last load.
    pub query: Query,
    /// The search field's text.
    pub search_text: String,
}

enum Message {
    Loaded {
        load: Load,
        neighbors: Option<Neighbors>,
        result: Result<GalleryPage, LoadError>,
    },
    SearchBarClosed {
        effects: Vec<Effect>,
        query: Query,
    },
    Search(SearchMessage),
    Favorite(Box<dyn FavoriteFeed>, Option<FavoriteChange>),
}

/// What the effects of one action act on.
#[derive(Default)]
struct Facts {
    toplist: Option<String>,
    text: String,
    query: Option<Query>,
    entered: Option<i32>,
    page: Option<i32>,
    date: Option<String>,
}

#[derive(Default)]
struct Pulling {
    refreshing: bool,
    waiting: Option<Vec<Pull>>,
}

/// The model of a gallery list.
pub struct GalleryListModel {
    lists: Arc<dyn Lists>,
    actions: GalleryActions,
    query: Query,
    search_text: String,
    pages: Paging,
    scope: Scope<Message>,
    loads: Slot,
    searches: Slot,
    favorites: Slot,
    search: Search,
    pulling: Pulling,
    scroll_resets: u64,
    dialog: Option<Dialog>,
    fab_hidden: bool,
    fab_expanded: bool,
    commands: Vec<Command>,
    changes: Changes,
}

impl GalleryListModel {
    /// The model of `destination`, restored from `saved` after a restart, and
    /// its first load. The home list, the subscriptions, What's hot and the
    /// toplist the host remembers start from their blank query; a gallery
    /// list starts from its own, and any other destination starts the home
    /// list.
    #[must_use]
    pub fn new(context: &Context, destination: &Target, saved: Option<&Saved>) -> Self {
        let lists = context.env.lists();
        let restored = match saved {
            Some(Saved::GalleryList(saved)) => Some(saved.clone()),
            _ => None,
        };
        let query = restored.as_ref().map_or_else(
            || match destination {
                Destination::Subscription => query::blank(query::SUBSCRIPTION),
                Destination::Whatshot => query::blank(query::WHATS_HOT),
                Destination::Toplist => query::toplist(&lists.recent_toplist()),
                Destination::GalleryList(query) => query.clone(),
                _ => query::blank(query::HOME),
            },
            |saved| saved.query.clone(),
        );
        let options = lists.search_options();
        let mut model = Self {
            actions: GalleryActions::new(context),
            lists,
            query,
            search_text: restored
                .as_ref()
                .map_or_else(String::new, |saved| saved.search_text.clone()),
            pages: Paging::new(),
            scope: Scope::new(context.env.handle()),
            loads: Slot::default(),
            searches: Slot::default(),
            favorites: Slot::default(),
            search: Search::new(context.env.searches(), options),
            pulling: Pulling::default(),
            scroll_resets: 0,
            dialog: None,
            fab_hidden: false,
            fab_expanded: false,
            commands: Vec::new(),
            changes: context.changes.clone(),
        };
        if restored.is_none() {
            model.query_shown();
        }
        let feed = context.env.details().favorites();
        model.scope.spawn(&model.favorites, favorites::next(feed));
        model.refresh();
        model
    }

    /// What the list shows.
    #[must_use]
    pub fn view(&self) -> View {
        let mode = self.mode();
        View {
            mode,
            title: self.title_of(
                mode,
                self.query.keyword.as_deref(),
                self.query.category,
                self.query.advanced_search,
            ),
            search_text: self.search_text.clone(),
            search_hint: if self.lists.ex_hentai() {
                SearchHint::ExHentai
            } else {
                SearchHint::EHentai
            },
            row_count: self.pages.rows().len(),
            body: self.body(),
            footer: match self.pages.append_state() {
                LoadState::Loading => Footer::Loading,
                LoadState::Error(LoadError::NoHits) | LoadState::NotLoading { .. } => Footer::None,
                LoadState::Error(error) => Footer::Failed(error.clone()),
            },
            refreshing: self.pulling.refreshing,
            pull_offered: list_pull::plan(PullAction::PullShown {
                settled: self.pages.refresh_state().is_settled(),
            })
            .contains(&Pull::OfferPull),
            scroll_resets: self.scroll_resets,
            fabs: FabBar {
                buttons: steps::update(&steps::Action::FabShown { mode })
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|effect| match effect {
                        Effect::OfferShuffle => Some(Fab::Shuffle),
                        Effect::OfferRefresh => Some(Fab::Refresh),
                        Effect::OfferGoTo => Some(Fab::GoTo),
                        Effect::OfferLastPage => Some(Fab::LastPage),
                        _ => None,
                    })
                    .collect(),
                hidden: self.fab_hidden,
                expanded: self.fab_expanded,
            },
            dialog: self.dialog.clone(),
            toplists: (mode == Mode::Toplist).then(|| {
                TOPLISTS
                    .iter()
                    .map(|keyword| ToplistEntry {
                        keyword,
                        title: self.title_of(Mode::Toplist, Some(keyword), -1, -1),
                        selected: self.query.keyword.as_deref() == Some(keyword),
                    })
                    .collect()
            }),
            search_bar: self.bar_view(),
            filter: self.filter(),
            quick_searches: self.quick_sheet(),
            notice: self.search.notice.clone(),
            actions: self.actions.view(),
        }
    }

    /// The loaded rows, first page first.
    #[must_use]
    pub fn rows(&self) -> &[Row] {
        self.pages.rows()
    }

    /// The query the list loads.
    #[must_use]
    pub const fn query(&self) -> &Query {
        &self.query
    }

    /// The covers to load into the caches while the row at `index` shows: the
    /// rows a few places before and after it. `grid` is the list of
    /// thumbnails, which looks further than the list with details.
    #[must_use]
    pub fn prefetch(&self, index: usize, grid: bool) -> Vec<Request> {
        let distance = if grid {
            THUMB_LIST_DISTANCE
        } else {
            DETAIL_LIST_DISTANCE
        };
        let mut places: Vec<usize> = around(index, distance, self.pages.rows().len())
            .into_iter()
            .flatten()
            .collect();
        places.dedup();
        places
            .into_iter()
            .map(|place| self.pages.rows()[place].thumbnail.clone())
            .collect()
    }

    /// The row at `index` shows: loads the page before or after the loaded
    /// ones when the row is close to their edge.
    pub fn item_shown(&mut self, index: usize) {
        if let Some(request) = self.pages.item_shown(index) {
            self.begin(&request);
            self.changes.bump();
        }
    }

    /// The retry button or tap of a failed load.
    pub fn retry(&mut self) {
        self.retry_failed();
        self.changes.bump();
    }

    /// The list was pulled down.
    pub fn pull(&mut self) {
        let at_start = self.pages.prepend_state().end_reached();
        let mut effects = list_pull::plan(PullAction::Pulled { at_start }).into_iter();
        while let Some(effect) = effects.next() {
            match effect {
                Pull::ShowRefreshing => self.pulling.refreshing = true,
                Pull::Reload => self.act(&steps::Action::ListPulled, &mut Facts::default()),
                Pull::RetryFailed => self.retry_failed(),
                Pull::AwaitLoads => {
                    self.pulling.waiting = Some(effects.by_ref().collect());
                    break;
                }
                Pull::HideRefreshing => self.pulling.refreshing = false,
                Pull::OfferPull => {}
            }
        }
        self.changes.bump();
    }

    /// Opens the gallery of the row at `index`.
    pub fn open(&mut self, index: usize) {
        if let Some(row) = self.pages.rows().get(index) {
            self.commands.push(Command::Navigate {
                destination: Destination::GalleryDetail {
                    gid: row.gallery.gallery_id,
                    token: row.gallery.token.clone(),
                    page: 0,
                },
                single_top: false,
            });
        }
    }

    /// A search was applied with `text`.
    pub fn search_applied(&mut self, text: &str) {
        let action = steps::Action::SearchApplied { mode: self.mode() };
        self.act(
            &action,
            &mut Facts {
                text: text.to_owned(),
                ..Facts::default()
            },
        );
        self.changes.bump();
    }

    /// The toplist `keyword` was picked in the side sheet.
    pub fn pick_toplist(&mut self, keyword: &str) {
        self.act(
            &steps::Action::ToplistPicked,
            &mut Facts {
                toplist: Some(keyword.to_owned()),
                ..Facts::default()
            },
        );
        self.changes.bump();
    }

    /// An action button was tapped.
    pub fn fab_tapped(&mut self, fab: Fab) {
        let mode = self.mode();
        self.fab_expanded = false;
        let action = match fab {
            Fab::Shuffle => steps::Action::ShuffleTapped,
            Fab::Refresh => steps::Action::RefreshTapped,
            Fab::GoTo => steps::Action::GoToTapped { mode },
            Fab::LastPage => steps::Action::LastPageTapped { mode },
        };
        self.act(&action, &mut Facts::default());
        self.changes.bump();
    }

    /// The page dialog's input was confirmed. An input that is not a page of
    /// the toplist keeps the dialog open with the reason; any other closes it
    /// and loads the page.
    pub fn submit_page(&mut self, input: &str) {
        if matches!(self.dialog, Some(Dialog::Page { .. })) {
            let mut facts = Facts {
                entered: input.trim().parse().ok(),
                ..Facts::default()
            };
            let action = steps::Action::PageEntered {
                page: facts.entered,
            };
            self.act(&action, &mut facts);
            if let Some(page) = facts.page {
                self.dialog = None;
                self.act(&steps::Action::PageChosen { page }, &mut facts);
            }
            self.changes.bump();
        }
    }

    /// The date dialog's pick, as the platform's picker writes it
    /// (`yyyy-MM-dd`).
    pub fn pick_date(&mut self, date: &str) {
        if self.dialog == Some(Dialog::Date) {
            self.dialog = None;
            self.act(
                &steps::Action::DateChosen,
                &mut Facts {
                    date: Some(date.to_owned()),
                    ..Facts::default()
                },
            );
            self.changes.bump();
        }
    }

    /// The dialog was cancelled.
    pub fn cancel_dialog(&mut self) {
        self.dialog = None;
        self.changes.bump();
    }

    /// Hides or shows the action buttons, as the search bar and scrolling do.
    pub fn set_fab_hidden(&mut self, hidden: bool) {
        self.fab_hidden = hidden;
        self.changes.bump();
    }

    /// Opens or closes the action buttons' menu.
    pub fn set_fab_expanded(&mut self, expanded: bool) {
        self.fab_expanded = expanded;
        self.changes.bump();
    }

    fn mode(&self) -> Mode {
        Mode::from_code(self.query.mode).unwrap_or(Mode::Normal)
    }

    fn body(&self) -> Body {
        match self.pages.refresh_state() {
            LoadState::Loading if !self.pulling.refreshing => Body::Spinner,
            LoadState::Error(error) => Body::Failed(error.clone()),
            LoadState::NotLoading { .. } if self.pages.rows().is_empty() => Body::Empty,
            _ => Body::Rows,
        }
    }
}

impl Model for GalleryListModel {
    fn saved(&self) -> Saved {
        Saved::GalleryList(ListSaved {
            query: self.query.clone(),
            search_text: self.search_text.clone(),
        })
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            match message {
                Message::Loaded {
                    load,
                    neighbors,
                    result,
                } => self.landed(load, neighbors, result),
                Message::SearchBarClosed { effects, query } => {
                    let mut facts = Facts {
                        query: Some(query),
                        ..Facts::default()
                    };
                    self.run(effects, &mut facts);
                }
                Message::Search(message) => self.search_message(message),
                Message::Favorite(feed, change) => self.favorite_changed(feed, change),
            }
            self.changes.bump();
        }
        let mut commands = std::mem::take(&mut self.commands);
        commands.extend(self.actions.pump());
        commands
    }

    fn answered(&mut self, tag: Tag, answer: Answer) {
        self.actions.answered(tag, &answer);
    }
}

#[cfg(test)]
mod bar_tests;
#[cfg(test)]
mod display_tests;
#[cfg(test)]
mod filter_tests;
#[cfg(test)]
mod quick_tests;
#[cfg(test)]
mod step_tests;
#[cfg(test)]
mod tests;
