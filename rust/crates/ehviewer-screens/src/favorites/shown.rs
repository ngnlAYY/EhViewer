//! The view of the screen: what the loaded pages, the query and the host's
//! stored categories show.

use ehviewer_screen_rules::favorites::{self as steps, Action, Category, Effect};
use ehviewer_screen_rules::list_selection as selection;

use super::{FabAction, FabBar, FavoritesModel, Name, Position, Search, SheetRow, Title, View};

impl FavoritesModel {
    /// What the screen shows, apart from the rows.
    #[must_use]
    pub fn view(&self) -> View {
        let heading = self.heading();
        let selecting = !self.selected.is_empty();
        let mut fab = FabBar {
            actions: self.fab_actions(selecting),
            hidden: self.fab_hidden && !selecting,
            expanded: self.fab_expanded,
        };
        if selection::update(selection::Action::SelectionShown { selecting })
            .contains(&selection::Effect::PinMenu)
        {
            fab.expanded = true;
        }
        View {
            title: Title {
                name: heading.name.clone(),
                keyword: heading
                    .with_keyword
                    .then(|| self.keyword.clone().unwrap_or_default()),
            },
            search: Search {
                bar: self.bar.bar.view(),
                text: self.bar.text.clone(),
                hint: heading.name,
            },
            body: self.pager.body(),
            footer: self.pager.footer(),
            refreshing: self.pager.refreshing,
            position: Position {
                scroll_resets: self.pager.scroll_resets,
                search_bar_resets: self.search_bar_resets,
            },
            selecting,
            fab,
            sheet: self
                .sheet
                .iter()
                .map(|row| SheetRow {
                    selected: row.category == self.category,
                    ..row.clone()
                })
                .collect(),
            dialog: self.dialog.clone(),
            check: self.check.progress(),
            notice: self.notice.clone(),
            actions: self.actions.view(),
        }
    }

    /// The rows whose covers load into the caches while the row at `index`
    /// shows. `grid` is the list of thumbnails, which looks further than the
    /// list with details.
    #[must_use]
    pub fn prefetch(&self, index: usize, grid: bool) -> Vec<usize> {
        self.pager.prefetch(index, grid)
    }

    /// The heading of the list's query: how its title, search and reloads
    /// behave.
    pub(super) fn heading(&self) -> Heading {
        let keyed = self.keyed();
        let mut heading = Heading::default();
        for effect in steps::update(Action::QueryShown {
            category: self.category,
            keyed,
        }) {
            match effect {
                Effect::NameLocal => heading.name = Name::Local,
                Effect::NameCloud => heading.name = Name::Cloud,
                Effect::NameCategory => heading.name = self.name_of(self.category),
                Effect::TitleNameKeyword => heading.with_keyword = true,
                Effect::SearchLocally => heading.locally = true,
                Effect::KeepPlaceOnRefresh => heading.keep_place = true,
                _ => {}
            }
        }
        heading
    }

    pub(super) fn keyed(&self) -> bool {
        self.keyword
            .as_deref()
            .is_some_and(|keyword| !keyword.trim().is_empty())
    }

    pub(super) fn name_of(&self, category: Category) -> Name {
        match category {
            Category::Local => Name::Local,
            Category::All => Name::Cloud,
            Category::Cloud(index) => Name::Category(
                self.names
                    .get(usize::from(index))
                    .cloned()
                    .unwrap_or_default(),
            ),
        }
    }

    /// Reads the names and counts of the categories.
    pub(super) fn rebuild_sheet(&mut self) {
        self.names = self.favorites.names();
        self.sheet = self.sheet_rows();
    }

    fn sheet_rows(&self) -> Vec<SheetRow> {
        let counts = self.favorites.counts();
        let mut rows = Vec::new();
        for effect in steps::update(Action::SheetShown {
            signed_in: self.favorites.signed_in(),
        }) {
            let categories: Vec<Category> = match effect {
                Effect::ListLocal => vec![Category::Local],
                Effect::ListCloud => vec![Category::All],
                Effect::ListCategories => (0..10).map(Category::Cloud).collect(),
                _ => Vec::new(),
            };
            for category in categories {
                let count = match category {
                    Category::Local => self.favorites.local_count(),
                    Category::All => count_of(self.favorites.cloud_count()),
                    Category::Cloud(index) => {
                        count_of(counts.get(usize::from(index)).copied().unwrap_or_default())
                    }
                };
                rows.push(SheetRow {
                    category,
                    name: self.name_of(category),
                    count,
                    selected: false,
                });
            }
        }
        rows
    }

    pub(super) fn fab_actions(&self, selecting: bool) -> Vec<FabAction> {
        let action = if selecting {
            Action::SelectionFabShown
        } else {
            Action::FabShown {
                category: self.category,
            }
        };
        steps::update(action)
            .into_iter()
            .filter_map(|effect| match effect {
                Effect::OfferShuffle => Some(FabAction::Shuffle),
                Effect::OfferGoTo => Some(FabAction::GoTo),
                Effect::OfferRefresh => Some(FabAction::Refresh),
                Effect::OfferLastPage => Some(FabAction::LastPage),
                Effect::OfferSelectAll => Some(FabAction::SelectAll),
                Effect::OfferDownload => Some(FabAction::Download),
                Effect::OfferDelete => Some(FabAction::Delete),
                Effect::OfferMove => Some(FabAction::Move),
                Effect::OfferCheckVersions => Some(FabAction::CheckVersions),
                _ => None,
            })
            .collect()
    }
}

pub(super) struct Heading {
    pub(super) name: Name,
    pub(super) with_keyword: bool,
    pub(super) locally: bool,
    pub(super) keep_place: bool,
}

impl Default for Heading {
    fn default() -> Self {
        Self {
            name: Name::Local,
            with_keyword: false,
            locally: false,
            keep_place: false,
        }
    }
}

fn count_of(count: i32) -> usize {
    usize::try_from(count).unwrap_or_default()
}
