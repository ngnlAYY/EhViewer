//! The selection, the action button, the queue commands and the dialogs of
//! the list.

use std::sync::Arc;

use ehviewer_domain::download::DownloadState;
use ehviewer_domain::entry_actions::label_selection;
use ehviewer_domain::screen::common_operations::{self as operations, Moving, Removal};
use ehviewer_domain::screen::list_selection::{self as selection, Tap};
use ehviewer_domain::screen::shell::destination::Destination;
use ehviewer_download::sort_mode::menu;

use super::{Dialog, DownloadsModel, Message, Notice};
use crate::env::SortMode;
use crate::gallery_detail::open_reader;
use crate::navigator::Command;
use crate::scope::Slot;

impl DownloadsModel {
    /// A card was tapped: it selects or deselects while anything is selected,
    /// otherwise the reader opens.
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

    /// A card was long-pressed: it is selected.
    pub fn long_press(&mut self, gallery_id: i64) {
        self.selecting(selection::Action::ItemLongPressed, gallery_id);
    }

    /// The select-all button: every download shown is selected.
    pub fn select_all(&mut self) {
        self.selecting(selection::Action::SelectAllTapped, 0);
    }

    /// The action button opened or closed its menu; the selection is cleared.
    pub fn toggle_menu(&mut self, expanded: bool) {
        self.selecting(selection::Action::MenuToggled { expanded }, 0);
    }

    fn selecting(&mut self, action: selection::Action, gallery_id: i64) {
        for effect in selection::plan(action) {
            match effect {
                selection::Effect::CheckItem => {
                    if self.shown.contains(&gallery_id) && !self.selected.contains(&gallery_id) {
                        self.selected.push(gallery_id);
                    }
                }
                selection::Effect::UncheckItem => self.selected.retain(|gid| *gid != gallery_id),
                selection::Effect::OpenItem => self.open_reader(gallery_id, true),
                selection::Effect::CheckLoaded => self.selected.clone_from(&self.shown),
                selection::Effect::OpenMenu => self.fab.expanded = true,
                selection::Effect::CloseMenu => self.fab.expanded = false,
                selection::Effect::ClearSelection => self.selected.clear(),
                selection::Effect::PinMenu
                | selection::Effect::OfferSelectionActions
                | selection::Effect::OfferListActions
                | selection::Effect::LockDrawer => {}
            }
        }
        self.changes.bump();
    }

    /// Opens the reader on a download; with `visit` the visit is recorded in
    /// the history first.
    fn open_reader(&mut self, gallery_id: i64, visit: bool) {
        let Some(item) = self.items.iter().find(|item| item.gid() == gallery_id) else {
            return;
        };
        let gallery = item.summary();
        if visit {
            self.details.record_history(gallery.clone());
        }
        let page = self.details.read_page(gallery_id);
        self.commands.push(open_reader(&gallery, page));
    }

    /// Opens a random download of the list in the reader.
    pub fn shuffle(&mut self) {
        if self.shown.is_empty() {
            return;
        }
        let range = usize::try_from(self.lists.random_range()).unwrap_or(0);
        let at = (range * self.shown.len() / 100).min(self.shown.len() - 1);
        self.open_reader(self.shown[at], false);
        self.fab.expanded = false;
        self.changes.bump();
    }

    /// The cover of a download was tapped: its detail screen opens.
    pub fn open_detail(&mut self, gallery_id: i64) {
        if let Some(item) = self.items.iter().find(|item| item.gid() == gallery_id) {
            self.commands.push(Command::Navigate {
                destination: Destination::GalleryDetail {
                    gid: gallery_id,
                    token: item.gallery.token.clone(),
                    page: 0,
                },
                single_top: false,
            });
        }
    }

    /// The image search button of the expanded search bar.
    pub fn open_image_search(&mut self) {
        self.commands.push(Command::Navigate {
            destination: Destination::ImageSearch,
            single_top: false,
        });
    }

    /// The button of a card starts its download.
    pub fn start(&mut self, gallery_id: i64) {
        if let Some(item) = self.items.iter().find(|item| item.gid() == gallery_id) {
            let work = self.downloads.start(item.summary(), None);
            self.run(work);
        }
    }

    /// The button of a card stops its download.
    pub fn stop(&mut self, gallery_id: i64) {
        let work = self.downloads.stop(gallery_id);
        self.run(work);
    }

    /// Starts every idle or failed download.
    pub fn start_all(&mut self) {
        let work = self.downloads.start_all();
        self.run(work);
    }

    /// Stops every download.
    pub fn stop_all(&mut self) {
        let work = self.downloads.stop_all();
        self.run(work);
    }

    /// Starts the unfinished downloads of the list from its end.
    pub fn start_all_reversed(&mut self) {
        let ids: Vec<i64> = self
            .shown
            .iter()
            .rev()
            .copied()
            .filter(|gid| {
                self.items
                    .iter()
                    .any(|item| item.gid() == *gid && item.state != DownloadState::Finished)
            })
            .collect();
        let work = self.downloads.start_range(ids);
        self.run(work);
    }

    /// Starts the selected downloads.
    pub fn start_selected(&mut self) {
        let ids = self.take_selection();
        let work = self.downloads.start_range(ids);
        self.run(work);
    }

    /// Stops the selected downloads.
    pub fn stop_selected(&mut self) {
        let ids = self.take_selection();
        let work = self.downloads.stop_range(ids);
        self.run(work);
    }

    fn take_selection(&mut self) -> Vec<i64> {
        self.fab.expanded = false;
        self.changes.bump();
        std::mem::take(&mut self.selected)
    }

    /// Asks to remove the selected downloads.
    pub fn remove_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.pending = self.take_selection();
        for effect in operations::plan(operations::Action::RemoveRequested) {
            if effect == operations::Effect::ConfirmRemove {
                self.dialog = Some(Dialog::RemoveSelected {
                    count: self.pending.len(),
                    remove_files: self.details.remove_files(),
                });
            }
        }
    }

    /// The removal was confirmed; `remove_files` is the state of the box.
    pub fn confirm_remove(&mut self, remove_files: bool) {
        if !matches!(self.dialog, Some(Dialog::RemoveSelected { .. })) {
            return;
        }
        self.dialog = None;
        let ids = std::mem::take(&mut self.pending);
        let items: Vec<_> = self
            .items
            .iter()
            .filter(|item| ids.contains(&item.gid()))
            .cloned()
            .collect();
        let (mut delete, mut files) = (false, false);
        for effect in operations::plan(operations::Action::RemovalConfirmed(Removal::Range {
            remove_files,
        })) {
            match effect {
                operations::Effect::RememberRemoveFiles => {
                    self.details.set_remove_files(remove_files);
                }
                operations::Effect::DeleteRange => delete = true,
                operations::Effect::DeleteFiles => files = true,
                _ => {}
            }
        }
        if delete {
            let downloads = Arc::clone(&self.downloads);
            self.scope.spawn(&Slot::default(), async move {
                let removed = downloads.delete_range(ids).await;
                if removed.is_ok() && files {
                    Message::Done(downloads.delete_files(items).await)
                } else {
                    Message::Done(removed)
                }
            });
        }
        self.changes.bump();
    }

    /// Asks which label the selected downloads move to.
    pub fn move_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.pending = self.take_selection();
        for effect in operations::plan(operations::Action::MoveRequested) {
            if effect == operations::Effect::PickLabel {
                self.dialog = Some(Dialog::MoveSelected {
                    count: self.pending.len(),
                    labels: self.downloads.labels(),
                });
            }
        }
    }

    /// A choice of the label menu: row 0 is the default group and row `n` the
    /// label at position `n - 1`.
    pub fn move_to(&mut self, row: usize) {
        let Some(Dialog::MoveSelected { labels, .. }) = &self.dialog else {
            return;
        };
        let Ok(slot) = label_selection(row, labels.len()) else {
            return;
        };
        let label = slot.map(|slot| labels[slot].clone());
        self.dialog = None;
        let ids = std::mem::take(&mut self.pending);
        for effect in operations::plan(operations::Action::LabelChosen(Moving::Range)) {
            if effect == operations::Effect::ChangeLabel
                && let Err(failure) = self.downloads.change_label(&ids, label.as_deref())
            {
                self.notice = Some(Notice::Failed(failure));
            }
        }
        self.reload();
        self.changes.bump();
    }

    /// Opens the sort menu.
    pub fn choose_sort(&mut self) {
        let current = self.downloads.options().sort;
        let modes = menu().to_vec();
        self.dialog = Some(Dialog::Sort {
            selected: modes
                .iter()
                .position(|mode| mode.field == current.field && mode.order == current.order),
            modes,
            group: current.group,
        });
        self.fab.expanded = false;
        self.changes.bump();
    }

    /// A sort mode was picked; `group` is the state of the box that groups by
    /// label.
    pub fn sort_picked(&mut self, index: usize, group: bool) {
        let Some(Dialog::Sort { modes, .. }) = &self.dialog else {
            return;
        };
        let Some(mode) = modes.get(index) else { return };
        let mode = SortMode { group, ..*mode };
        self.dialog = None;
        if mode != self.downloads.options().sort
            && let Err(failure) = self.downloads.sort(mode)
        {
            self.notice = Some(Notice::Failed(failure));
        }
        self.reload();
        self.changes.bump();
    }

    /// Opens the menu of the states to show.
    pub fn choose_state(&mut self) {
        let mut states = vec![None];
        states.extend(
            [
                DownloadState::None,
                DownloadState::Waiting,
                DownloadState::Downloading,
                DownloadState::Finished,
                DownloadState::Failed,
            ]
            .map(Some),
        );
        self.dialog = Some(Dialog::State {
            selected: states
                .iter()
                .position(|state| *state == self.filter.state)
                .unwrap_or(0),
            states,
        });
        self.fab.expanded = false;
        self.changes.bump();
    }

    /// A state was picked.
    pub fn state_picked(&mut self, index: usize) {
        let Some(Dialog::State { states, .. }) = &self.dialog else {
            return;
        };
        let Some(state) = states.get(index) else {
            return;
        };
        self.filter.state = *state;
        self.dialog = None;
        self.reload();
        self.changes.bump();
    }

    /// Opens the confirmation that forgets every reading progress.
    pub fn reset_progress(&mut self) {
        self.dialog = Some(Dialog::ResetProgress);
        self.changes.bump();
    }

    /// Forgets how far every download was read.
    pub fn confirm_reset(&mut self) {
        if self.dialog != Some(Dialog::ResetProgress) {
            return;
        }
        self.dialog = None;
        if let Err(failure) = self.downloads.reset_reading_progress() {
            self.notice = Some(Notice::Failed(failure));
        }
        self.reload();
        self.changes.bump();
    }

    /// The search bar expanded or collapsed.
    pub fn set_search_expanded(&mut self, expanded: bool) {
        self.search_expanded = expanded;
        self.fab.hidden = expanded;
        if expanded {
            self.selected.clear();
        }
        self.changes.bump();
    }

    /// The text of the search field changed.
    pub fn search_text(&mut self, text: &str) {
        text.clone_into(&mut self.search_text);
        self.changes.bump();
    }

    /// The text was submitted: it filters the list.
    pub fn submit_search(&mut self, text: &str) {
        text.clone_into(&mut self.search_text);
        text.clone_into(&mut self.filter.keyword);
        self.search_expanded = false;
        self.fab.hidden = false;
        self.reload();
        self.changes.bump();
    }

    /// A suggested label was tapped: the field names it and the list shows it.
    pub fn suggestion_tapped(&mut self, label: &str) {
        self.search_text = format!("{}{label}", super::LABEL_PREFIX);
        self.search_expanded = false;
        self.show_group(Some(label));
    }
}
