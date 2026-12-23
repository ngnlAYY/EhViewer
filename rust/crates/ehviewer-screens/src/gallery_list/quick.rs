//! The quick search sheet: the saved searches, adding the list as one,
//! deleting, opening and reordering them.

use std::sync::Arc;

use ehviewer_domain::destination::Destination;
use ehviewer_domain::library::QuickSearchSnapshot;
use ehviewer_domain::list_order::{delete_positions, finish_drag};
use ehviewer_domain::quick_search::{
    self, Created, NameError, Saved as SavedSearch, saved_progress,
};
use ehviewer_screen_rules::quick_searches::{self as steps, Action, Effect, NameCheck};

use super::pager::PagedScreen;
use super::search::SearchMessage;
use super::view::{Dialog, NameRejection, Notice, QuickRow, QuickSheet, Title};
use super::{GalleryListModel, Message, query};
use crate::env::QuickSearch;
use crate::navigator::{Command, Query};

#[derive(Default)]
pub(super) struct Quick {
    rows: Vec<QuickSearch>,
    loaded: bool,
    /// The cursor a saved quick search resumes from: one past the first
    /// gallery shown at the last duplicate check.
    next: i64,
    adding: bool,
    swiped: Option<usize>,
}

/// What the effects of one action act on.
#[derive(Default)]
struct Facts {
    first_visible: Option<usize>,
    index: Option<usize>,
    duplicate: Option<String>,
    named: Option<(String, bool)>,
    moved: Vec<usize>,
}

impl GalleryListModel {
    /// What the quick search sheet shows.
    #[must_use]
    pub fn quick_sheet(&self) -> QuickSheet {
        let quick = &self.search.quick;
        QuickSheet {
            rows: quick
                .rows
                .iter()
                .map(|row| QuickRow {
                    id: row.id,
                    name: row.name.clone(),
                })
                .collect(),
            loaded: quick.loaded,
            // Saving reads the rows, which belong to the query only once
            // every load has ended well.
            add_enabled: [
                self.pager.pages.refresh_state(),
                self.pager.pages.prepend_state(),
                self.pager.pages.append_state(),
            ]
            .iter()
            .all(|state| state.is_settled()),
        }
    }

    /// The sheet was shown: loads the saved quick searches.
    pub fn quick_sheet_shown(&mut self) {
        self.quick_act(Action::SheetShown, &mut Facts::default());
    }

    /// The sheet's help button.
    pub fn quick_help(&mut self) {
        self.quick_act(Action::ReadmeTapped, &mut Facts::default());
    }

    /// The sheet's add button, while the row at `first_visible` is the first
    /// the list shows.
    pub fn quick_add_tapped(&mut self, first_visible: usize) {
        let action = Action::AddTapped {
            mode: self.query.mode,
        };
        self.quick_act(
            action,
            &mut Facts {
                first_visible: Some(first_visible),
                ..Facts::default()
            },
        );
    }

    /// The name dialog's input. A name that is empty or taken keeps the
    /// dialog open with the reason; any other is saved, and the dialog closes
    /// once the quick search is stored.
    pub fn submit_quick_name(&mut self, input: &str, save_progress: bool) {
        if !matches!(self.dialog, Some(Dialog::QuickSearchName { .. })) || self.search.quick.adding
        {
            return;
        }
        let names: Vec<String> = self
            .search
            .quick
            .rows
            .iter()
            .map(|row| row.name.clone())
            .collect();
        let check = match quick_search::create(input, save_progress, self.search.quick.next, &names)
        {
            Created::Rejected(NameError::Empty) => NameCheck::Empty,
            Created::Rejected(NameError::Duplicate) => NameCheck::Taken,
            Created::Name { .. } => NameCheck::Free,
        };
        self.quick_act(
            Action::NameChecked(check),
            &mut Facts {
                named: Some((input.to_owned(), save_progress)),
                ..Facts::default()
            },
        );
    }

    /// The quick search at `index` was swiped away: asks before deleting.
    pub fn quick_delete_swiped(&mut self, index: usize) {
        if index < self.search.quick.rows.len() {
            self.quick_act(
                Action::DeleteSwiped,
                &mut Facts {
                    index: Some(index),
                    ..Facts::default()
                },
            );
        }
    }

    /// The answer to the question whether to delete the swiped quick search.
    pub fn answer_quick_delete(&mut self, confirmed: bool) {
        if matches!(self.dialog, Some(Dialog::DeleteQuickSearch { .. })) {
            self.dialog = None;
            let index = self.search.quick.swiped.take();
            self.quick_act(
                Action::DeleteAnswered { confirmed },
                &mut Facts {
                    index,
                    ..Facts::default()
                },
            );
        }
    }

    /// The quick search at `index` was tapped.
    pub fn quick_tapped(&mut self, index: usize) {
        if index < self.search.quick.rows.len() {
            let action = Action::QuickSearchTapped {
                mode: self.query.mode,
            };
            self.quick_act(
                action,
                &mut Facts {
                    index: Some(index),
                    ..Facts::default()
                },
            );
        }
    }

    /// A drag moved the quick search at `from` to `to`; the rows it moved
    /// are stored.
    pub fn quick_moved(&mut self, from: usize, to: usize) {
        let count = self.search.quick.rows.len();
        if from >= count || to >= count {
            return;
        }
        let row = self.search.quick.rows.remove(from);
        self.search.quick.rows.insert(to, row);
        let (Ok(count), Ok(from), Ok(to)) =
            (i32::try_from(count), i32::try_from(from), i32::try_from(to))
        else {
            return;
        };
        let reindex = finish_drag(count, from, to).unwrap_or_default();
        let mut moved = Vec::new();
        for (slot, position) in reindex.indices.iter().zip(&reindex.positions) {
            if let Some(row) = usize::try_from(*slot)
                .ok()
                .and_then(|slot| self.search.quick.rows.get_mut(slot).map(|row| (slot, row)))
            {
                row.1.position = *position;
                moved.push(row.0);
            }
        }
        self.quick_act(
            Action::DragStopped {
                changed: !moved.is_empty(),
            },
            &mut Facts {
                moved,
                ..Facts::default()
            },
        );
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.search.notice = None;
        self.base.bump();
    }

    pub(super) fn quick_loaded(&mut self, rows: Vec<QuickSearch>) {
        self.search.quick.rows = rows;
        self.search.quick.loaded = true;
    }

    /// The store answered an add. A stored quick search joins the sheet, the
    /// dialog's save-progress choice is remembered and the dialog closes; a
    /// refusal leaves the dialog open.
    pub(super) fn quick_added(&mut self, added: Option<QuickSearch>, save_progress: bool) {
        self.search.quick.adding = false;
        if let Some(added) = added {
            self.search.quick.rows.push(added);
            self.search.searches.set_save_progress(save_progress);
            self.dialog = None;
        }
    }

    fn quick_act(&mut self, action: Action, facts: &mut Facts) {
        let mut next = Some(action);
        while let Some(action) = next.take() {
            let Ok(effects) = steps::update(action) else {
                break;
            };
            for effect in effects {
                next = self.quick_effect(effect, facts);
                if next.is_some() {
                    break;
                }
            }
        }
        self.base.bump();
    }

    /// Runs one effect; a report of what it found is the next action.
    fn quick_effect(&mut self, effect: Effect, facts: &mut Facts) -> Option<Action> {
        match effect {
            Effect::LoadQuickSearches => {
                let searches = Arc::clone(&self.search.searches);
                self.base.spawn(&self.search.quick_load, async move {
                    Message::Search(SearchMessage::QuickLoaded(searches.quick_searches().await))
                });
            }
            Effect::ShowReadme => self.dialog = Some(Dialog::QuickSearchHelp),
            Effect::ShowImageSearchRefused => {
                self.search.notice = Some(Notice::ImageSearchNotQuickSearch);
            }
            Effect::CheckDuplicate => return self.check_duplicate(facts),
            Effect::ShowDuplicate => {
                self.search.notice = facts.duplicate.take().map(Notice::DuplicateQuickSearch);
            }
            Effect::AskName => {
                self.dialog = Some(Dialog::QuickSearchName {
                    initial: self.quick_name(),
                    save_progress: self.search.searches.save_progress(),
                    rejection: None,
                });
            }
            Effect::RejectEmptyName => self.reject_name(NameRejection::Empty),
            Effect::RejectTakenName => self.reject_name(NameRejection::Taken),
            Effect::InsertQuickSearch => self.insert_quick_search(facts),
            // The store's answer appends the quick search and remembers the
            // choice; the swiped row resets in the renderer.
            Effect::AppendQuickSearch | Effect::RememberSaveProgress | Effect::ResetSwipe => {}
            Effect::ConfirmDelete => {
                if let Some(row) = facts
                    .index
                    .and_then(|index| self.search.quick.rows.get(index))
                {
                    self.dialog = Some(Dialog::DeleteQuickSearch {
                        name: row.name.clone(),
                    });
                    self.search.quick.swiped = facts.index;
                }
            }
            Effect::DeleteQuickSearch => {
                if let Some(row) = facts
                    .index
                    .and_then(|index| self.search.quick.rows.get(index))
                    .cloned()
                {
                    let searches = Arc::clone(&self.search.searches);
                    self.write(async move { searches.remove_quick_search(row).await });
                }
            }
            Effect::RenumberQuickSearches => self.renumber(facts.index),
            Effect::RemoveQuickSearch => {
                if let Some(index) = facts
                    .index
                    .filter(|&index| index < self.search.quick.rows.len())
                {
                    self.search.quick.rows.remove(index);
                }
            }
            Effect::OpenList => {
                if let Some(query) = self.quick_query(facts.index) {
                    self.base.navigate(Destination::GalleryList(query));
                }
            }
            Effect::ReplaceList => {
                if let Some(query) = self.quick_query(facts.index) {
                    self.set_query(query);
                }
            }
            Effect::RefreshList => self.refresh(),
            Effect::ShowFab => self.fab_hidden = false,
            Effect::CloseSheet => self.base.command(Command::CloseSideSheet),
            Effect::SaveOrder => {
                let rows: Vec<QuickSearch> = facts
                    .moved
                    .iter()
                    .filter_map(|&slot| self.search.quick.rows.get(slot).cloned())
                    .collect();
                let searches = Arc::clone(&self.search.searches);
                self.write(async move { searches.save_quick_search_order(rows).await });
            }
        }
        None
    }

    /// Checks the list against the saved quick searches, as of the first
    /// gallery it shows.
    fn check_duplicate(&mut self, facts: &mut Facts) -> Option<Action> {
        let first = facts
            .first_visible
            .and_then(|index| self.pager.pages.rows().get(index))?
            .gallery
            .gallery_id;
        let saved: Vec<SavedSearch> = self
            .search
            .quick
            .rows
            .iter()
            .map(|row| SavedSearch {
                query: row.query.clone(),
                name: row.name.clone(),
            })
            .collect();
        let check = quick_search::check(&self.snapshot(), &saved, first).ok()?;
        self.search.quick.next = check.next;
        facts.duplicate = check.duplicate.map(|index| saved[index].name.clone());
        Some(Action::DuplicateChecked {
            duplicate: check.duplicate.is_some(),
        })
    }

    fn insert_quick_search(&mut self, facts: &mut Facts) {
        let Some((input, save_progress)) = facts.named.take() else {
            return;
        };
        self.search.quick.adding = true;
        let (searches, snapshot, next) = (
            Arc::clone(&self.search.searches),
            self.snapshot(),
            self.search.quick.next,
        );
        self.base.spawn(&self.search.quick_add, async move {
            let added = searches
                .add_quick_search(snapshot, input, save_progress, next)
                .await;
            Message::Search(SearchMessage::QuickAdded {
                added,
                save_progress,
            })
        });
    }

    fn reject_name(&mut self, reason: NameRejection) {
        if let Some(Dialog::QuickSearchName { rejection, .. }) = &mut self.dialog {
            *rejection = Some(reason);
        }
    }

    /// The rows after the deleted one move up by one place.
    fn renumber(&mut self, removed: Option<usize>) {
        let rows = &mut self.search.quick.rows;
        let positions: Vec<i32> = rows.iter().map(|row| row.position).collect();
        let Some(removed) = removed.and_then(|index| i32::try_from(index).ok()) else {
            return;
        };
        let reindex = delete_positions(&positions, removed).unwrap_or_default();
        for (slot, position) in reindex.indices.iter().zip(&reindex.positions) {
            if let Some(row) = usize::try_from(*slot)
                .ok()
                .and_then(|slot| rows.get_mut(slot))
            {
                row.position = *position;
            }
        }
    }

    /// A write of the stores that nothing waits for.
    fn write(&mut self, work: impl std::future::Future<Output = ()> + Send + 'static) {
        self.base.spawn(&self.search.writes, async move {
            work.await;
            Message::Search(SearchMessage::Written)
        });
    }

    fn snapshot(&self) -> QuickSearchSnapshot {
        QuickSearchSnapshot {
            mode: self.query.mode,
            category: self.query.category,
            keyword: self.query.keyword.clone(),
            advanced_search: self.query.advanced_search,
            minimum_rating: self.query.minimum_rating,
            page_from: self.query.page_from,
            page_to: self.query.page_to,
        }
    }

    /// The list the quick search at `index` opens, resuming from the cursor
    /// its name ends with.
    fn quick_query(&self, index: Option<usize>) -> Option<Query> {
        let row = self.search.quick.rows.get(index?)?;
        Some(Query {
            category: row.query.category,
            keyword: row.query.keyword.clone(),
            language: self.lists.search_options().language,
            advanced_search: row.query.advanced_search,
            minimum_rating: row.query.minimum_rating,
            page_from: row.query.page_from,
            page_to: row.query.page_to,
            next: saved_progress(&row.name).map(|progress| progress.to_string()),
            ..query::blank(row.query.mode)
        })
    }

    /// The name the dialog starts with: the list's title, with the kind of
    /// list where the screen's title is the application's name, or the keyword
    /// when the list has no title.
    fn quick_name(&self) -> Title {
        let title = self.title_of(
            self.mode(),
            self.query.keyword.as_deref(),
            self.query.category,
            self.query.advanced_search,
            false,
        );
        match title {
            Title::None => Title::Keyword(self.query.keyword.clone().unwrap_or_default()),
            title => title,
        }
    }
}
