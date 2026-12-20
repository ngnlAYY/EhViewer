//! The favorites screen's model.
//!
//! [`FavoritesModel`] shows the local favorites or one cloud category and runs
//! what the screen offers over [`Favorites`]. Every step is decided by
//! `ehviewer_screen_rules::favorites` (the title, the category sheet, the
//! action buttons, the order of the effects of each action and the paging of
//! each kind of list), `favorite_batch` (the batch a delete or a move runs) and
//! `list_selection`; the model holds the state and runs the effects.
//!
//! - **Category.** The sheet lists the local favorites and, when signed in,
//!   every cloud favorite and the ten cloud categories with their names and
//!   counts. A pick loads the category, remembers it for the next start,
//!   shows the action buttons and closes the sheet.
//! - **Search.** The bar (`crate::search_bar`) suggests the recorded
//!   searches that start with the text, then the tags of its last word, as a
//!   search of the device on the local favorites and of the site on the cloud.
//!   A submitted search collapses the bar, is recorded unless it is empty and
//!   loads the category with its keyword; a recorded search's delete button
//!   asks first.
//! - **Paging.** The local favorites page twenty at a time from the device,
//!   narrowed by the keyword when it is not blank. A cloud category pages by
//!   the site's links (`ehviewer_screen_rules::list_paging`), drops a gallery
//!   an earlier page of the load listed, and remembers the categories' names
//!   and counts each page shows. One load runs at a time.
//! - **Action buttons.** Shuffle opens a random local favorite; go to asks for
//!   a date and loads from it; refresh and a pull load from the start; last
//!   page loads the oldest favorites. While anything is selected the buttons
//!   are select all, download, delete and move.
//! - **Selection.** A long press selects, a tap selects or deselects while
//!   anything is selected and otherwise opens the gallery's detail screen.
//!   Opening the search bar clears the selection.
//! - **Batches.** Download takes the selection and downloads it as the
//!   gallery action sheet does ([`GalleryActions`]): the listed downloads
//!   resume and the new ones start in one label. Delete takes the selection,
//!   asks to confirm and runs the batch for the list's category; move asks where to (the local favorites
//!   and, when signed in, the ten cloud categories), takes the selection and
//!   runs the batch from the list's category to the pick. The list reloads
//!   after a batch unless it changed nothing; a failure is a [`Notice`] and
//!   the list reloads anyway.
//!
//! The model keeps the category, the keyword, the cursors and the search
//! field's text across a restart ([`FavoritesSaved`]); the loaded pages are
//! read again.

mod actions;
mod bar;
mod load;
mod shown;
mod view;

use std::convert::Infallible;
use std::sync::Arc;

use ehviewer_domain::catalog_state::Navigation;
use ehviewer_domain::contracts::GalleryFavoritesPage;
use ehviewer_domain::favorite_batch::Plan;
use ehviewer_screen_rules::favorites::{Action, Category, Effect};
use ehviewer_screen_rules::list_paging::Load;
use ehviewer_screen_rules::list_pull::{self, Action as PullAction, Effect as Pull};

pub use view::{
    Destination, Dialog, Entry, FabAction, FabBar, Name, Notice, Position, Search, SheetRow, Title,
    View,
};

use crate::account_button::AccountButton;
use crate::env::{Details, Failure, Favorites, ListDisplay, Lists, LocalPage};
use crate::gallery_actions::GalleryActions;
use crate::gallery_list::row_meta::RowMeta;
use crate::gallery_list::{Paging, Row};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::search_bar::{Bar, Loaded};
use crate::view::Changes;

/// What the model keeps of the screen across a restart.
#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct FavoritesSaved {
    /// The category the list shows.
    pub category: Category,
    /// The keyword the list was searched with.
    pub keyword: Option<String>,
    /// The cursors of the last load.
    pub navigation: Navigation,
    /// The search field's text.
    pub search_text: String,
}

enum Message {
    Local {
        load: Load,
        result: Result<LocalPage, Failure>,
    },
    Cloud {
        load: Load,
        result: Result<GalleryFavoritesPage, Failure>,
    },
    Batch {
        rest: Vec<Effect>,
        result: Result<(), Failure>,
    },
    Suggestions(Loaded<Infallible>),
    Written,
}

/// What an action's effects act on, besides the model.
#[derive(Default)]
struct Facts {
    category: Option<Category>,
    keyword: String,
    date: Option<String>,
}

/// The batch a delete or a move is preparing.
#[derive(Default)]
struct Batch {
    galleries: Vec<ehviewer_domain::contracts::GalleryItemSummary>,
    destinations: Vec<Category>,
    destination: Option<Category>,
    plan: Option<Plan>,
}

#[derive(Default)]
struct Pulling {
    refreshing: bool,
    waiting: Option<Vec<Pull>>,
}

/// The model of the favorites screen.
pub struct FavoritesModel {
    favorites: Arc<dyn Favorites>,
    lists: Arc<dyn Lists>,
    details: Arc<dyn Details>,
    category: Category,
    keyword: Option<String>,
    navigation: Navigation,
    search_text: String,
    bar: Bar<Infallible>,
    pages: Paging,
    scope: Scope<Message>,
    loads: Slot,
    bar_loads: Slot,
    bar_writes: Slot,
    pulling: Pulling,
    scroll_resets: u64,
    search_bar_resets: u64,
    selected: Vec<i64>,
    batch: Batch,
    fab_hidden: bool,
    fab_expanded: bool,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
    actions: GalleryActions,
    row_meta: RowMeta,
    commands: Vec<Command>,
    changes: Changes,
    account: AccountButton,
}

impl FavoritesModel {
    /// The screen, restored from `saved` after a restart or else showing the
    /// category the host remembers, and its first load.
    #[must_use]
    pub fn new(context: &Context, saved: Option<&Saved>) -> Self {
        let favorites = context.env.favorites();
        let restored = match saved {
            Some(Saved::Favorites(saved)) => Some(saved.clone()),
            _ => None,
        };
        let mut model = Self {
            lists: context.env.lists(),
            details: context.env.details(),
            category: Category::Local,
            keyword: None,
            navigation: Navigation::default(),
            search_text: String::new(),
            bar: Bar::new(true, context.env.searches()),
            pages: Paging::new(),
            scope: Scope::new(context.env.handle()),
            loads: Slot::default(),
            bar_loads: Slot::default(),
            bar_writes: Slot::default(),
            pulling: Pulling::default(),
            scroll_resets: 0,
            search_bar_resets: 0,
            selected: Vec::new(),
            batch: Batch::default(),
            fab_hidden: false,
            fab_expanded: false,
            dialog: None,
            notice: None,
            actions: GalleryActions::new(context),
            row_meta: RowMeta::default(),
            commands: Vec::new(),
            changes: context.changes.clone(),
            account: AccountButton::new(context),
            favorites,
        };
        if let Some(saved) = restored {
            model.category = saved.category;
            model.keyword = saved.keyword;
            model.navigation = saved.navigation;
            model.search_text = saved.search_text;
        } else {
            model.category =
                Category::from_id(model.favorites.recent_category()).unwrap_or(Category::Local);
            model.query_shown();
        }
        model.refresh();
        model
    }

    /// The loaded favorites, first page first.
    #[must_use]
    pub fn rows(&self) -> &[Row] {
        self.pages.rows()
    }

    /// The row at `index` shows: loads the page after the loaded ones when
    /// the row is close to their edge.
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
                Pull::Reload => {
                    self.act(Action::ListPulled, &mut Facts::default());
                }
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

    /// The category `category` was picked in the side sheet.
    pub fn pick_category(&mut self, category: Category) {
        self.act(
            Action::CategoryPicked,
            &mut Facts {
                category: Some(category),
                ..Facts::default()
            },
        );
        self.changes.bump();
    }

    /// Hides or shows the action buttons, as scrolling does.
    pub fn set_fab_hidden(&mut self, hidden: bool) {
        if self.fab_hidden != hidden {
            self.fab_hidden = hidden;
            self.changes.bump();
        }
    }

    /// Forgets the message shown.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.changes.bump();
    }

    /// The list's category.
    #[must_use]
    pub const fn category(&self) -> Category {
        self.category
    }

    /// The account button of the screen's search bar.
    #[must_use]
    pub const fn account(&self) -> &AccountButton {
        &self.account
    }

    /// The account button of the screen's search bar, for its inputs.
    pub const fn account_mut(&mut self) -> &mut AccountButton {
        &mut self.account
    }

    /// The download of the selection, for the answer to its label question.
    pub const fn actions_mut(&mut self) -> &mut GalleryActions {
        &mut self.actions
    }

    /// How the list lays out its rows, as the settings store it.
    #[must_use]
    pub fn display(&self) -> ListDisplay {
        self.lists.display()
    }

    /// Whether gallery `gallery_id` is in the download list.
    #[must_use]
    pub fn downloaded(&self, gallery_id: i64) -> bool {
        self.details.has_download(gallery_id)
    }

    /// Cached download membership for `gallery_id`.
    #[must_use]
    pub fn downloaded_cached(&self, gallery_id: i64) -> bool {
        self.row_meta.is_downloaded(gallery_id)
    }

    /// The page the reader stopped at in gallery `gallery_id`, counted from
    /// one, once the gallery was read past its first page.
    #[must_use]
    pub fn read_progress(&self, gallery_id: i64) -> Option<i32> {
        self.actions.read_progress(gallery_id)
    }

    /// Cached reading progress (1-based) for `gallery_id`.
    #[must_use]
    pub fn read_progress_cached(&self, gallery_id: i64) -> Option<i32> {
        self.row_meta.read_progress(gallery_id)
    }

    /// Whether gallery `gallery_id` is currently selected.
    #[must_use]
    pub fn is_selected(&self, gallery_id: i64) -> bool {
        self.selected.contains(&gallery_id)
    }

    /// The search bar view without cloning the list rows.
    #[must_use]
    pub fn search_view(&self) -> crate::search_bar::SearchBar {
        self.bar.view(&self.search_text)
    }

    pub(super) fn refresh_row_meta(&mut self) {
        let include_reads = self.lists.display().show_progress;
        self.row_meta.refresh(
            self.details.as_ref(),
            self.pages.rows().iter().map(|row| row.gallery.gallery_id),
            include_reads,
        );
    }

    fn deliver(&mut self, message: Message) {
        match message {
            Message::Local { load, result } => self.landed_local(load, result),
            Message::Cloud { load, result } => self.landed_cloud(load, result),
            Message::Batch { rest, result } => {
                if let Err(failure) = result {
                    self.notice = Some(Notice::Failed(failure));
                }
                self.run(rest, &mut Facts::default());
            }
            Message::Suggestions(loaded) => self.suggestions_loaded(loaded),
            Message::Written => {}
        }
    }
}

impl Model for FavoritesModel {
    fn saved(&self) -> Saved {
        Saved::Favorites(FavoritesSaved {
            category: self.category,
            keyword: self.keyword.clone(),
            navigation: self.navigation.clone(),
            search_text: self.search_text.clone(),
        })
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            self.deliver(message);
            self.changes.bump();
        }
        let mut commands = std::mem::take(&mut self.commands);
        commands.extend(self.account.pump());
        commands.extend(self.actions.pump());
        if self.actions.take_downloads_changed() {
            self.refresh_row_meta();
        }
        commands
    }

    fn answered(&mut self, tag: Tag, answer: Answer) {
        self.actions.answered(tag, &answer);
    }

    fn on_resume(&mut self) {
        self.refresh_row_meta();
    }

    fn drawer_wanted(&self) -> bool {
        !self.bar.expanded() && self.selected.is_empty()
    }

    fn handles_back(&self) -> bool {
        self.bar.expanded() || self.fab_expanded
    }

    fn back(&mut self) -> bool {
        if self.bar.expanded() {
            self.search_bar_toggled(false);
            true
        } else if self.fab_expanded {
            self.toggle_menu(false);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod batch_tests;
#[cfg(test)]
mod selection_tests;
#[cfg(test)]
mod tests;
