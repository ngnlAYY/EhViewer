//! Snapshot validation and the mutable queue used by the reducer.

use std::collections::{HashMap, HashSet, VecDeque};

use super::{
    DownloadEntry, DownloadQueueError, DownloadQueueSnapshot, DownloadState, DownloadStateChange,
};

pub(super) fn state_changes(
    previous_entries: Vec<DownloadEntry>,
    current_entries: &[DownloadEntry],
) -> Vec<DownloadStateChange> {
    previous_entries
        .into_iter()
        .zip(current_entries)
        .filter_map(|(previous, current)| {
            (previous.state != current.state).then_some(DownloadStateChange {
                gallery_id: current.gallery_id,
                previous: previous.state,
                current: current.state,
            })
        })
        .collect()
}

pub(super) fn validate_gallery_id(gallery_id: i64) -> Result<(), DownloadQueueError> {
    if gallery_id > 0 {
        Ok(())
    } else {
        Err(DownloadQueueError::NonPositiveGalleryId(gallery_id))
    }
}

pub(super) fn validate_command_gallery_ids(gallery_ids: &[i64]) -> Result<(), DownloadQueueError> {
    let mut seen = HashSet::with_capacity(gallery_ids.len());
    for &gallery_id in gallery_ids {
        validate_gallery_id(gallery_id)?;
        if !seen.insert(gallery_id) {
            return Err(DownloadQueueError::DuplicateCommandGalleryId(gallery_id));
        }
    }
    Ok(())
}

pub(super) fn validate_snapshot(
    snapshot: &DownloadQueueSnapshot,
) -> Result<(), DownloadQueueError> {
    let states = entry_states(&snapshot.entries)?;

    if let Some(current) = snapshot.current {
        validate_gallery_id(current)?;
        let Some(&state) = states.get(&current) else {
            return Err(DownloadQueueError::MissingCurrent(current));
        };
        if state != DownloadState::Downloading {
            return Err(DownloadQueueError::CurrentState {
                gallery_id: current,
                actual: state,
            });
        }
    }
    for entry in &snapshot.entries {
        if entry.state == DownloadState::Downloading && snapshot.current != Some(entry.gallery_id) {
            return Err(DownloadQueueError::UnexpectedDownloading(entry.gallery_id));
        }
    }

    let mut waiting = HashSet::with_capacity(snapshot.waiting.len());
    for &gallery_id in &snapshot.waiting {
        validate_gallery_id(gallery_id)?;
        if !waiting.insert(gallery_id) {
            return Err(DownloadQueueError::DuplicateWaiting(gallery_id));
        }
        let Some(&state) = states.get(&gallery_id) else {
            return Err(DownloadQueueError::MissingWaiting(gallery_id));
        };
        if state != DownloadState::Waiting {
            return Err(DownloadQueueError::WaitingState {
                gallery_id,
                actual: state,
            });
        }
    }
    for entry in &snapshot.entries {
        if entry.state == DownloadState::Waiting && !waiting.contains(&entry.gallery_id) {
            return Err(DownloadQueueError::OrphanWaiting(entry.gallery_id));
        }
    }
    Ok(())
}

pub(super) fn entry_states(
    entries: &[DownloadEntry],
) -> Result<HashMap<i64, DownloadState>, DownloadQueueError> {
    let mut states = HashMap::with_capacity(entries.len());
    for entry in entries {
        validate_gallery_id(entry.gallery_id)?;
        if states.insert(entry.gallery_id, entry.state).is_some() {
            return Err(DownloadQueueError::DuplicateEntry(entry.gallery_id));
        }
    }
    Ok(states)
}

pub(super) struct MutableDownloadQueue {
    pub(super) entries: Vec<DownloadEntry>,
    pub(super) waiting: VecDeque<i64>,
    pub(super) current: Option<i64>,
}

impl MutableDownloadQueue {
    pub(super) fn entry_mut(&mut self, gallery_id: i64) -> Option<&mut DownloadEntry> {
        self.entries
            .iter_mut()
            .find(|entry| entry.gallery_id == gallery_id)
    }

    pub(super) fn start_one(&mut self, gallery_id: i64) -> Result<(), DownloadQueueError> {
        if self.current == Some(gallery_id) {
            return Ok(());
        }
        let Some(entry) = self.entry_mut(gallery_id) else {
            return Err(DownloadQueueError::MissingStartEntry(gallery_id));
        };
        if entry.state != DownloadState::Waiting {
            entry.state = DownloadState::Waiting;
            self.waiting.push_back(gallery_id);
        }
        Ok(())
    }

    pub(super) fn start_range(&mut self, gallery_ids: &[i64]) {
        for &gallery_id in gallery_ids {
            let Some(entry) = self.entry_mut(gallery_id) else {
                continue;
            };
            if entry.state.can_start_range() {
                entry.state = DownloadState::Waiting;
                self.waiting.push_back(gallery_id);
            }
        }
    }

    pub(super) fn start_all(&mut self) {
        let gallery_ids = self
            .entries
            .iter()
            .filter(|entry| entry.state.can_start_all())
            .map(|entry| entry.gallery_id)
            .collect::<Vec<_>>();
        for gallery_id in gallery_ids {
            if let Some(entry) = self.entry_mut(gallery_id) {
                entry.state = DownloadState::Waiting;
                self.waiting.push_back(gallery_id);
            }
        }
    }

    pub(super) fn stop_one(&mut self, gallery_id: i64) -> (bool, Option<i64>) {
        if self.current == Some(gallery_id) {
            self.current = None;
            if let Some(entry) = self.entry_mut(gallery_id) {
                entry.state = DownloadState::None;
            }
            return (true, Some(gallery_id));
        }
        let waiting_position = self
            .waiting
            .iter()
            .position(|&waiting| waiting == gallery_id);
        if let Some(position) = waiting_position {
            self.waiting.remove(position);
            if let Some(entry) = self.entry_mut(gallery_id) {
                entry.state = DownloadState::None;
            }
            return (true, None);
        }
        (false, None)
    }

    pub(super) fn stop_all(&mut self) -> Option<i64> {
        for gallery_id in self.waiting.drain(..).collect::<Vec<_>>() {
            if let Some(entry) = self.entry_mut(gallery_id) {
                entry.state = DownloadState::None;
            }
        }
        let cancelled = self.current.take();
        if let Some(gallery_id) = cancelled
            && let Some(entry) = self.entry_mut(gallery_id)
        {
            entry.state = DownloadState::None;
        }
        cancelled
    }

    pub(super) fn stop_range(&mut self, gallery_ids: &[i64]) -> (bool, Option<i64>) {
        let selected = gallery_ids.iter().copied().collect::<HashSet<_>>();
        let cancel_gallery_id = self.current.filter(|current| selected.contains(current));
        if let Some(gallery_id) = cancel_gallery_id {
            self.current = None;
            if let Some(entry) = self.entry_mut(gallery_id) {
                entry.state = DownloadState::None;
            }
        }

        let waiting_to_stop = self
            .waiting
            .iter()
            .copied()
            .filter(|gallery_id| selected.contains(gallery_id))
            .collect::<Vec<_>>();
        self.waiting
            .retain(|gallery_id| !selected.contains(gallery_id));
        for gallery_id in &waiting_to_stop {
            if let Some(entry) = self.entry_mut(*gallery_id) {
                entry.state = DownloadState::None;
            }
        }
        (
            cancel_gallery_id.is_some() || !waiting_to_stop.is_empty(),
            cancel_gallery_id,
        )
    }

    pub(super) fn finish(
        &mut self,
        gallery_id: i64,
        failed: bool,
    ) -> Result<(), DownloadQueueError> {
        if self.current != Some(gallery_id) {
            return Err(DownloadQueueError::FinishNotCurrent {
                gallery_id,
                current: self.current,
            });
        }
        self.current = None;
        if let Some(entry) = self.entry_mut(gallery_id) {
            entry.state = if failed {
                DownloadState::Failed
            } else {
                DownloadState::Finished
            };
        }
        Ok(())
    }

    pub(super) fn activate_next(&mut self) -> Result<Option<i64>, DownloadQueueError> {
        if self.current.is_some() {
            return Ok(None);
        }
        let Some(gallery_id) = self.waiting.pop_front() else {
            return Ok(None);
        };
        let Some(entry) = self.entry_mut(gallery_id) else {
            return Err(DownloadQueueError::MissingWaiting(gallery_id));
        };
        if entry.state != DownloadState::Waiting {
            return Err(DownloadQueueError::WaitingState {
                gallery_id,
                actual: entry.state,
            });
        }
        entry.state = DownloadState::Downloading;
        self.current = Some(gallery_id);
        Ok(Some(gallery_id))
    }

    pub(super) fn into_snapshot(self) -> DownloadQueueSnapshot {
        DownloadQueueSnapshot {
            entries: self.entries,
            waiting: self.waiting.into(),
            current: self.current,
        }
    }
}
