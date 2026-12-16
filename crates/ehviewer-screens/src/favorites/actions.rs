//! The steps of the screen's actions: the domain's effects, run in order.

use ehviewer_domain::catalog_state::{Action as Cursor, Navigation};
use ehviewer_domain::favorite_batch;
use ehviewer_domain::screen::favorites::{self as steps, Action, Category, Effect};
use ehviewer_domain::screen::list_selection::{self as selection, Tap};
use ehviewer_domain::screen::shell::destination::Destination;

use super::{Batch, Dialog, FabAction, Facts, FavoritesModel, Message, view};
use crate::gallery_detail::open_reader;
use crate::navigator::Command;
use crate::scope::Slot;

/// The ten cloud categories.
const CLOUD_CATEGORIES: u8 = 10;

impl FavoritesModel {
    /// Plans `action` and runs its effects; an effect that reports what
    /// happened has that report planned next.
    pub(super) fn act(&mut self, action: Action, facts: &mut Facts) {
        let mut next = Some(action);
        while let Some(action) = next.take() {
            next = self.run(steps::plan(action), facts);
        }
    }

    /// Runs `effects` in order; the first effect that reports returns the
    /// report and the effects after it are not run.
    pub(super) fn run(&mut self, effects: Vec<Effect>, facts: &mut Facts) -> Option<Action> {
        let mut effects = effects.into_iter();
        while let Some(effect) = effects.next() {
            match effect {
                Effect::LoadCategory => {
                    self.category = facts.category.unwrap_or(Category::Local);
                    self.keyword = None;
                    self.navigation = Navigation::default();
                    self.search_text.clear();
                    self.query_shown();
                }
                Effect::RefreshList => self.refresh(),
                Effect::RememberCategory => {
                    self.favorites
                        .set_recent_category(facts.category.unwrap_or(Category::Local).id());
                }
                Effect::ShowFab => self.fab_hidden = false,
                Effect::HideFab => self.fab_hidden = true,
                Effect::CloseSheet => self.commands.push(Command::CloseSideSheet),
                Effect::SearchCategory => {
                    self.keyword =
                        Some(facts.keyword.clone()).filter(|keyword| !keyword.is_empty());
                    self.navigation = Navigation::default();
                    self.query_shown();
                }
                Effect::ClearSelection => self.selected.clear(),
                Effect::OpenRandomLocal => {
                    if let Some(gallery) = self.favorites.random_local() {
                        self.open_gallery(gallery.gallery_id, gallery.token);
                    }
                }
                Effect::PickDate => self.dialog = Some(Dialog::Date),
                Effect::SeekDate => {
                    let date = facts.date.clone().unwrap_or_default();
                    self.navigation = self.navigation.apply(&Cursor::Seek(date));
                }
                Effect::ResetPosition => self.navigation = Navigation::default(),
                Effect::JumpToOldest => {
                    let index = Cursor::Index {
                        cursor: Some("1".to_owned()),
                        forward: false,
                    };
                    self.navigation = self.navigation.apply(&index);
                }
                Effect::TakeSelection => self.take_selection(),
                Effect::DownloadSelection => self.download_batch(),
                Effect::ConfirmDelete => {
                    self.dialog = Some(Dialog::ConfirmDelete {
                        count: self.batch.galleries.len(),
                    });
                }
                Effect::PlanDelete => {
                    let plan = favorite_batch::delete(self.category);
                    self.batch.plan = Some(plan);
                    return Some(Action::DeletePlanned {
                        refresh: plan.refresh,
                    });
                }
                Effect::ListLocal => self.batch.destinations.push(Category::Local),
                Effect::ListCategories => {
                    self.batch
                        .destinations
                        .extend((0..CLOUD_CATEGORIES).map(Category::Cloud));
                }
                Effect::PickDestination => {
                    let destinations = self
                        .batch
                        .destinations
                        .iter()
                        .map(|category| view::Destination {
                            category: *category,
                            name: self.name_of(*category),
                        })
                        .collect();
                    self.dialog = Some(Dialog::Move { destinations });
                }
                Effect::PlanMove => {
                    let destination = self.batch.destination?;
                    let Ok(plan) = favorite_batch::move_to(self.category, destination) else {
                        return None;
                    };
                    self.batch.plan = Some(plan);
                    return Some(Action::MovePlanned {
                        refresh: plan.refresh,
                    });
                }
                Effect::RunBatch => {
                    let rest: Vec<Effect> = effects.by_ref().collect();
                    self.run_batch(rest);
                }
                _ => {}
            }
        }
        None
    }

    fn take_selection(&mut self) {
        let taken = std::mem::take(&mut self.selected);
        self.batch.galleries = self
            .pages
            .rows()
            .iter()
            .filter(|row| taken.contains(&row.gallery.gallery_id))
            .map(|row| row.gallery.clone())
            .collect();
        self.fab_expanded = false;
    }

    fn download_batch(&mut self) {
        let galleries = std::mem::take(&mut self.batch.galleries);
        let details = std::sync::Arc::clone(&self.details);
        self.scope.spawn(&Slot::default(), async move {
            for gallery in galleries {
                if let Err(failure) = details.start_download(gallery).await {
                    return Message::Downloaded(Err(failure));
                }
            }
            Message::Downloaded(Ok(()))
        });
    }

    /// Runs the planned batch on the taken galleries; `rest` runs once it
    /// ended, whether it failed or not.
    fn run_batch(&mut self, rest: Vec<Effect>) {
        let Some(plan) = self.batch.plan.take() else {
            return;
        };
        let galleries = std::mem::take(&mut self.batch.galleries);
        let work = self.favorites.run_batch(
            plan,
            galleries,
            self.category.id(),
            self.batch.destination.take().map(Category::id),
        );
        self.scope.spawn(&Slot::default(), async move {
            Message::Batch {
                rest,
                result: work.await,
            }
        });
    }

    /// A favorite was tapped: it selects or deselects while anything is
    /// selected, otherwise its detail screen opens.
    pub fn tap(&mut self, gallery_id: i64) {
        let tap = if self.selected.is_empty() {
            Tap::NotSelecting
        } else {
            Tap::Selecting {
                checked: self.selected.contains(&gallery_id),
            }
        };
        self.selecting(selection::Action::ItemTapped(tap), gallery_id);
    }

    /// A favorite was long-pressed: it is selected.
    pub fn long_press(&mut self, gallery_id: i64) {
        self.selecting(selection::Action::ItemLongPressed, gallery_id);
    }

    /// The select-all button: every favorite loaded is selected.
    pub fn select_all(&mut self) {
        self.selecting(selection::Action::SelectAllTapped, 0);
    }

    /// The action buttons' menu opened or closed; the selection is cleared.
    pub fn toggle_menu(&mut self, expanded: bool) {
        self.selecting(selection::Action::MenuToggled { expanded }, 0);
    }

    fn selecting(&mut self, action: selection::Action, gallery_id: i64) {
        for effect in selection::plan(action) {
            match effect {
                selection::Effect::CheckItem => {
                    let loaded = self
                        .pages
                        .rows()
                        .iter()
                        .any(|row| row.gallery.gallery_id == gallery_id);
                    if loaded && !self.selected.contains(&gallery_id) {
                        self.selected.push(gallery_id);
                    }
                }
                selection::Effect::UncheckItem => self.selected.retain(|gid| *gid != gallery_id),
                selection::Effect::OpenItem => self.open_detail(gallery_id),
                selection::Effect::CheckLoaded => {
                    self.selected = self
                        .pages
                        .rows()
                        .iter()
                        .map(|row| row.gallery.gallery_id)
                        .collect();
                }
                selection::Effect::OpenMenu => self.fab_expanded = true,
                selection::Effect::CloseMenu => self.fab_expanded = false,
                selection::Effect::ClearSelection => self.selected.clear(),
                selection::Effect::PinMenu
                | selection::Effect::OfferSelectionActions
                | selection::Effect::OfferListActions
                | selection::Effect::LockDrawer => {}
            }
        }
        self.changes.bump();
    }

    /// The image search button of the search bar.
    pub fn open_image_search(&mut self) {
        self.commands.push(Command::Navigate {
            destination: Destination::ImageSearch,
            single_top: false,
        });
        self.changes.bump();
    }

    /// Opens the detail screen of a loaded favorite.
    pub fn open_detail(&mut self, gallery_id: i64) {
        let token = self
            .pages
            .rows()
            .iter()
            .find(|row| row.gallery.gallery_id == gallery_id)
            .map(|row| row.gallery.token.clone());
        if let Some(token) = token {
            self.open_gallery(gallery_id, token);
        }
    }

    fn open_gallery(&mut self, gid: i64, token: String) {
        self.commands.push(Command::Navigate {
            destination: Destination::GalleryDetail {
                gid,
                token,
                page: 0,
            },
            single_top: false,
        });
    }

    /// Opens the reader on a loaded favorite at the page it was read to, and
    /// records the visit in the history.
    pub fn open_reader(&mut self, gallery_id: i64) {
        let gallery = self
            .pages
            .rows()
            .iter()
            .find(|row| row.gallery.gallery_id == gallery_id)
            .map(|row| row.gallery.clone());
        if let Some(gallery) = gallery {
            self.details.record_history(gallery.clone());
            let page = self.details.read_page(gallery_id);
            self.commands.push(open_reader(&gallery, page));
        }
    }

    /// An action button was tapped.
    pub fn fab_tapped(&mut self, fab: FabAction) {
        let selected = !self.selected.is_empty();
        let action = match fab {
            FabAction::Shuffle => Action::ShuffleTapped,
            FabAction::GoTo => Action::GoToTapped,
            FabAction::Refresh => Action::RefreshTapped,
            FabAction::LastPage => Action::LastPageTapped,
            FabAction::SelectAll => {
                self.select_all();
                return;
            }
            FabAction::Download if selected => Action::DownloadTapped,
            FabAction::Delete if selected => Action::DeleteTapped,
            FabAction::Move if selected => Action::MoveTapped {
                signed_in: self.favorites.signed_in(),
            },
            FabAction::Download | FabAction::Delete | FabAction::Move => return,
        };
        self.fab_expanded = false;
        if matches!(
            action,
            Action::DownloadTapped | Action::DeleteTapped | Action::MoveTapped { .. }
        ) {
            self.batch = Batch::default();
        }
        self.act(action, &mut Facts::default());
        self.changes.bump();
    }

    /// The date dialog's pick, as the platform's picker writes it
    /// (`yyyy-MM-dd`).
    pub fn pick_date(&mut self, date: &str) {
        if self.dialog == Some(Dialog::Date) {
            self.dialog = None;
            self.act(
                Action::DateChosen,
                &mut Facts {
                    date: Some(date.to_owned()),
                    ..Facts::default()
                },
            );
            self.changes.bump();
        }
    }

    /// The delete was confirmed: the batch for the list's category runs.
    pub fn confirm_delete(&mut self) {
        if matches!(self.dialog, Some(Dialog::ConfirmDelete { .. })) {
            self.dialog = None;
            self.act(Action::DeleteConfirmed, &mut Facts::default());
            self.changes.bump();
        }
    }

    /// The row `index` of the move dialog was picked: the selection is taken
    /// and the batch to that category runs.
    pub fn move_to(&mut self, index: usize) {
        if !matches!(self.dialog, Some(Dialog::Move { .. })) {
            return;
        }
        if let Ok(destination) = favorite_batch::destination(index, self.batch.destinations.len()) {
            self.dialog = None;
            self.batch.destination = Some(destination);
            self.act(Action::DestinationPicked, &mut Facts::default());
            self.batch.destinations.clear();
            self.changes.bump();
        }
    }

    /// The dialog was cancelled: a cancelled delete leaves nothing selected
    /// and a cancelled move keeps the selection.
    pub fn cancel_dialog(&mut self) {
        self.dialog = None;
        self.batch = Batch::default();
        self.changes.bump();
    }
}
