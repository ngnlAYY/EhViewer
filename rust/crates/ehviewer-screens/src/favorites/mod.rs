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
//!   counts, as read when the screen opens, resumes, shows the sheet
//!   ([`FavoritesModel::sheet_opened`]) or changes them. A pick loads the
//!   category, remembers it for the next start, shows the action buttons and
//!   closes the sheet.
//! - **Search.** The bar (`crate::search_bar`) searches the device on the
//!   local favorites and the site on the cloud; a submitted search loads the
//!   category with its keyword.
//! - **Paging.** The local favorites page twenty at a time from the device,
//!   narrowed by the keyword when it is not blank. A cloud category pages by
//!   the site's links (`ehviewer_screen_rules::list_paging`), drops a gallery
//!   an earlier page of the load listed, and remembers the categories' names
//!   and counts each page shows. One load runs at a time.
//! - **Batches.** Download takes the selection and downloads it as the
//!   gallery action sheet does ([`GalleryActions`]): the listed downloads
//!   resume and the new ones start in one label. Delete takes the selection,
//!   asks to confirm and runs the batch for the list's category; move asks
//!   where to (the local favorites and, when signed in, the ten cloud
//!   categories), takes the selection and runs the batch from the list's
//!   category to the pick. The list reloads after a batch unless it changed
//!   nothing; a failure is a [`Notice`] and the list reloads anyway.
//! - **Newer versions.** On the local favorites,
//!   [`FavoritesModel::has_newer`] says which rows have a newer version, read
//!   with each page, when the screen resumes and on every step of a check;
//!   cloud rows never say so. The action button that checks, offered on the
//!   local favorites only, checks every local favorite, loaded or not
//!   (`crate::version_check`).
//!
//! The model keeps the category, the keyword, the cursors and the search
//! field's text across a restart ([`FavoritesSaved`]); the loaded pages are
//! read again.

mod actions;
mod bar;
mod load;
mod shown;
mod view;

use std::collections::HashSet;
use std::convert::Infallible;
use std::sync::Arc;

use ehviewer_domain::catalog_state::Navigation;
use ehviewer_domain::contracts::GalleryFavoritesPage;
use ehviewer_domain::entry_actions::Slot as FavoriteSlot;
use ehviewer_domain::favorite_batch::Plan;
use ehviewer_screen_rules::favorites::{Action, Category, Effect};
use ehviewer_screen_rules::list_paging::Load;

pub use view::{
    Destination, Dialog, FabAction, FabBar, Name, Notice, Position, Search, SheetRow, Title, View,
};

use crate::account_button::{self, AccountButton};
use crate::base::Base;
use crate::env::{
    Details, Failure, FavoriteChange, FavoriteFeed, Favorites, ListDisplay, Lists, LocalPage,
    Versions,
};
use crate::gallery_actions::{GalleryActions, feed_next};
use crate::gallery_list::Row;
use crate::gallery_list::pager::{PagedScreen as _, Pager};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::Slot;
use crate::search_bar::{Answered, Bar, BarHost, Searching};
use crate::version_check::{Update, VersionCheck};
use crate::view::RowChanges;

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
    Bar(Answered<Infallible>),
    Favorite(Box<dyn FavoriteFeed>, Option<FavoriteChange>),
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

/// The model of the favorites screen.
pub struct FavoritesModel {
    favorites: Arc<dyn Favorites>,
    lists: Arc<dyn Lists>,
    details: Arc<dyn Details>,
    versions: Arc<dyn Versions>,
    check: VersionCheck,
    /// The loaded local favorites known to have a newer version.
    newer: HashSet<i64>,
    category: Category,
    keyword: Option<String>,
    navigation: Navigation,
    bar: BarHost<Infallible>,
    pager: Pager,
    base: Base<Message>,
    loads: Slot,
    search_bar_resets: u64,
    selected: Vec<i64>,
    batch: Batch,
    fab_hidden: bool,
    fab_expanded: bool,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
    actions: GalleryActions,
    account: AccountButton,
    names: Vec<String>,
    /// The rows of the category sheet, as last read, none selected.
    sheet: Vec<SheetRow>,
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
            versions: context.env.versions(),
            check: VersionCheck::new(context),
            newer: HashSet::new(),
            category: Category::Local,
            keyword: None,
            navigation: Navigation::default(),
            bar: BarHost::new(Bar::new(true, context.env.searches()), String::new()),
            pager: Pager::default(),
            base: Base::new(context),
            loads: Slot::default(),
            search_bar_resets: 0,
            selected: Vec::new(),
            batch: Batch::default(),
            fab_hidden: false,
            fab_expanded: false,
            dialog: None,
            notice: None,
            actions: GalleryActions::new(context),
            account: AccountButton::new(context),
            names: Vec::new(),
            sheet: Vec::new(),
            favorites,
        };
        if let Some(saved) = restored {
            model.category = saved.category;
            model.keyword = saved.keyword;
            model.navigation = saved.navigation;
            model.bar.text = saved.search_text;
        } else {
            model.category =
                Category::from_id(model.favorites.recent_category()).unwrap_or(Category::Local);
            model.query_shown();
        }
        model.rebuild_sheet();
        let feed = model.details.favorites();
        model.base.detach(feed_next(feed, Message::Favorite));
        model.refresh();
        model
    }

    /// The loaded favorites, first page first.
    #[must_use]
    pub fn rows(&self) -> &[Row] {
        self.pager.pages.rows()
    }

    /// Which rows changed.
    #[must_use]
    pub const fn row_changes(&self) -> &RowChanges {
        self.pager.pages.row_changes()
    }

    /// The row at `index` shows: loads the page after the loaded ones when
    /// the row is close to their edge.
    pub fn item_shown(&mut self, index: usize) {
        if self.load_around(index) {
            self.base.bump();
        }
    }

    /// The retry button or tap of a failed load.
    pub fn retry(&mut self) {
        self.retry_failed();
        self.base.bump();
    }

    /// The list was pulled down.
    pub fn pull(&mut self) {
        self.pulled();
        self.base.bump();
    }

    /// The category sheet opens: reads the names and counts again.
    pub fn sheet_opened(&mut self) {
        self.rebuild_sheet();
        self.base.bump();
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
        self.base.bump();
    }

    /// Hides or shows the action buttons, as scrolling does.
    pub fn set_fab_hidden(&mut self, hidden: bool) {
        if self.fab_hidden != hidden {
            self.fab_hidden = hidden;
            self.base.bump();
        }
    }

    /// Forgets the message shown.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.base.bump();
    }

    /// What the account button of the screen's search bar shows.
    #[must_use]
    pub fn account_view(&self) -> account_button::View {
        self.account.view()
    }

    /// How the list lays out its rows, as the settings store it.
    #[must_use]
    pub fn display(&self) -> ListDisplay {
        self.lists.display()
    }

    /// Whether the gallery of a loaded row is in the download list.
    #[must_use]
    pub fn downloaded(&self, gallery_id: i64) -> bool {
        self.pager.downloaded(gallery_id)
    }

    /// The page the reader stopped at in the gallery of a loaded row, counted
    /// from one, when progress shows and it was read past its first page.
    #[must_use]
    pub fn read_progress(&self, gallery_id: i64) -> Option<i32> {
        self.pager.read_progress(gallery_id)
    }

    /// Whether gallery `gallery_id` is currently selected.
    #[must_use]
    pub fn is_selected(&self, gallery_id: i64) -> bool {
        self.selected.contains(&gallery_id)
    }

    pub(super) fn refresh_row_meta(&mut self) {
        self.pager
            .refresh_meta(self.details.as_ref(), self.lists.display());
        self.refresh_newer();
    }

    /// Reads which loaded local favorites have a newer version and marks the
    /// rows whose answer flipped.
    fn refresh_newer(&mut self) {
        let newer = if self.category == Category::Local {
            let gids: Vec<i64> = self
                .rows()
                .iter()
                .map(|row| row.gallery.gallery_id)
                .collect();
            self.versions.newer(&gids).into_keys().collect()
        } else {
            HashSet::new()
        };
        let before = std::mem::replace(&mut self.newer, newer);
        let after = &self.newer;
        self.pager.pages.mark_where(|row| {
            let gallery_id = row.gallery.gallery_id;
            before.contains(&gallery_id) != after.contains(&gallery_id)
        });
    }

    /// Whether the gallery of a loaded row has a newer version; never on a
    /// cloud list.
    #[must_use]
    pub fn has_newer(&self, gallery_id: i64) -> bool {
        self.category == Category::Local && self.newer.contains(&gallery_id)
    }

    /// Stops the check for newer versions.
    pub fn cancel_version_check(&mut self) {
        self.check.cancel();
        self.base.bump();
    }

    /// Takes `selected` as the selection and marks the rows it flips.
    fn select(&mut self, selected: Vec<i64>) {
        let before = std::mem::replace(&mut self.selected, selected);
        let after = &self.selected;
        self.pager.pages.mark_where(|row| {
            let gallery_id = row.gallery.gallery_id;
            before.contains(&gallery_id) != after.contains(&gallery_id)
        });
    }

    /// A favorite changed somewhere: the sheet reads its counts again, and the
    /// local list reloads when the change touches it.
    fn favorite_changed(&mut self, feed: Box<dyn FavoriteFeed>, change: Option<FavoriteChange>) {
        let Some(change) = change else { return };
        self.base.detach(feed_next(feed, Message::Favorite));
        self.rebuild_sheet();
        let touched = FavoriteSlot::from_id(change.slot) == Some(FavoriteSlot::Local)
            || self.pager.pages.refresh_state().is_loading()
            || self
                .rows()
                .iter()
                .any(|row| row.gallery.gallery_id == change.gallery_id);
        if self.category == Category::Local && touched {
            self.reload_in_place();
        }
    }

    fn deliver(&mut self, message: Message) {
        match message {
            Message::Local { load, result } => self.landed_local(load, result),
            Message::Cloud { load, result } => self.landed_cloud(load, result),
            Message::Batch { rest, result } => {
                if let Err(failure) = result {
                    self.notice = Some(Notice::Failed(failure));
                }
                self.rebuild_sheet();
                self.run(rest, &mut Facts::default());
            }
            Message::Bar(Answered::Suggestions(loaded)) => self.suggestions_loaded(loaded),
            Message::Bar(Answered::Written) => {}
            Message::Favorite(feed, change) => self.favorite_changed(feed, change),
        }
    }
}

impl Model for FavoritesModel {
    fn saved(&self) -> Saved {
        Saved::Favorites(FavoritesSaved {
            category: self.category,
            keyword: self.keyword.clone(),
            navigation: self.navigation.clone(),
            search_text: self.bar.text.clone(),
        })
    }

    fn actions(&mut self) -> Option<&mut GalleryActions> {
        Some(&mut self.actions)
    }

    fn search(&mut self) -> Option<&mut dyn Searching> {
        Some(self)
    }

    fn account(&mut self) -> Option<&mut AccountButton> {
        Some(&mut self.account)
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
        let shown = std::mem::take(&mut self.sheet);
        self.rebuild_sheet();
        if self.sheet != shown {
            self.base.bump();
        }
    }

    fn drawer_wanted(&self) -> bool {
        !self.bar.bar.expanded() && self.selected.is_empty()
    }

    fn handles_back(&self) -> bool {
        self.bar.bar.expanded() || self.fab_expanded
    }

    fn back(&mut self) -> bool {
        if self.bar.bar.expanded() {
            self.set_search_expanded(false);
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
#[cfg(test)]
mod version_tests;
