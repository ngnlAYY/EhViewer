//! Download-queue state transitions.
//!
//! The caller supplies a complete queue snapshot and one command. This module
//! validates the snapshot, applies the command deterministically, and returns
//! state changes plus the task identifiers whose workers should start or
//! cancel. Persisted entries first pass through [`recover_download_queue`] after
//! a process restart. This module never opens a database, starts a service,
//! accesses a destination path, or performs network or file IO.

use std::fmt;

mod queue;
use queue::{
    MutableDownloadQueue, entry_states, state_changes, validate_command_gallery_ids,
    validate_gallery_id, validate_snapshot,
};

pub mod progress;

/// Persisted lifecycle state of one gallery download.
///
/// Each variant is a distinct scheduler state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum DownloadState {
    /// A corrupted state that bulk commands must ignore.
    Invalid,
    /// The task exists but is neither queued nor active.
    None,
    /// The task is waiting in the FIFO queue.
    Waiting,
    /// The single task currently owned by the download worker.
    Downloading,
    /// The task completed successfully.
    Finished,
    /// The task reached a terminal failure and may be retried.
    Failed,
}

impl DownloadState {
    /// Normalizes volatile queue states after a process restart.
    ///
    /// Waiting and active workers do not survive process death, so both become
    /// [`Self::None`]. Terminal and invalid persisted states remain unchanged.
    #[must_use]
    pub const fn after_process_restart(self) -> Self {
        match self {
            Self::Waiting | Self::Downloading => Self::None,
            state => state,
        }
    }

    const fn can_start_range(self) -> bool {
        matches!(self, Self::None | Self::Finished | Self::Failed)
    }

    const fn can_start_all(self) -> bool {
        matches!(self, Self::None | Self::Failed)
    }
}

/// One download and its current lifecycle state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadEntry {
    /// Positive remote gallery identifier used as the stable queue key.
    pub gallery_id: i64,
    /// Current persisted/ephemeral lifecycle state.
    pub state: DownloadState,
}

/// Complete platform-independent view of the download scheduler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadQueueSnapshot {
    /// Downloads in the current stable display/start-all order.
    pub entries: Vec<DownloadEntry>,
    /// Positive gallery identifiers in FIFO waiting order.
    pub waiting: Vec<i64>,
    /// The active gallery identifier, or `None` while the worker is idle.
    pub current: Option<i64>,
}

/// One command applied atomically to a [`DownloadQueueSnapshot`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadCommand {
    /// Starts or retries one existing task, including invalid and finished states.
    StartOne {
        /// Gallery identifier selected by the caller.
        gallery_id: i64,
    },
    /// Starts eligible selected tasks in the caller's order.
    StartRange {
        /// Unique gallery identifiers selected by the caller.
        gallery_ids: Vec<i64>,
    },
    /// Starts every idle or failed task in snapshot entry order.
    StartAll,
    /// Starts the next waiting task only when the worker is idle.
    ActivateNext,
    /// Stops one active or waiting task and advances the queue when necessary.
    StopOne {
        /// Gallery identifier selected by the caller.
        gallery_id: i64,
    },
    /// Stops selected active/waiting tasks, then advances the FIFO once.
    StopRange {
        /// Unique gallery identifiers selected by the caller.
        gallery_ids: Vec<i64>,
    },
    /// Stops the active task and clears the complete waiting queue.
    StopAll,
    /// Records the active worker's terminal result and advances the queue.
    Finish {
        /// Gallery identifier reported by the active worker.
        gallery_id: i64,
        /// Whether the worker reached a failed rather than successful terminal state.
        failed: bool,
    },
}

/// Final state change for one download produced by a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadStateChange {
    /// Gallery identifier whose state changed.
    pub gallery_id: i64,
    /// State in the validated input snapshot.
    pub previous: DownloadState,
    /// State after the command and automatic FIFO advancement.
    pub current: DownloadState,
}

/// Deterministic result of one download-queue command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadQueuePlan {
    /// Complete validated scheduler state after applying the command.
    pub snapshot: DownloadQueueSnapshot,
    /// Final state changes in stable snapshot entry order.
    pub changes: Vec<DownloadStateChange>,
    /// Task whose worker must be started, if this command advanced the queue.
    pub start_gallery_id: Option<i64>,
    /// Active task whose worker must be cancelled, if explicitly stopped.
    pub cancel_gallery_id: Option<i64>,
}

/// Structural reason that a queue snapshot or command cannot be reduced safely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadQueueError {
    /// A snapshot entry or command used a non-positive gallery identifier.
    NonPositiveGalleryId(i64),
    /// Two snapshot entries used the same gallery identifier.
    DuplicateEntry(i64),
    /// The active identifier did not exist in the entry list.
    MissingCurrent(i64),
    /// The active entry was not in the downloading state.
    CurrentState {
        /// Active gallery identifier.
        gallery_id: i64,
        /// Unexpected state found in the snapshot.
        actual: DownloadState,
    },
    /// An entry was downloading but was not the unique active task.
    UnexpectedDownloading(i64),
    /// A gallery identifier appeared more than once in the waiting FIFO.
    DuplicateWaiting(i64),
    /// A waiting identifier did not exist in the entry list.
    MissingWaiting(i64),
    /// A FIFO entry was not in the waiting state.
    WaitingState {
        /// Gallery identifier present in the FIFO.
        gallery_id: i64,
        /// Unexpected state found in the entry list.
        actual: DownloadState,
    },
    /// An entry was marked waiting but absent from the waiting FIFO.
    OrphanWaiting(i64),
    /// A range command repeated one gallery identifier.
    DuplicateCommandGalleryId(i64),
    /// A single-task start command referenced no snapshot entry.
    MissingStartEntry(i64),
    /// A finish callback did not identify the active task.
    FinishNotCurrent {
        /// Gallery identifier reported by the callback.
        gallery_id: i64,
        /// Active task in the validated snapshot.
        current: Option<i64>,
    },
}

impl fmt::Display for DownloadQueueError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonPositiveGalleryId(gallery_id) => {
                write!(
                    formatter,
                    "gallery identifier must be positive: {gallery_id}"
                )
            }
            Self::DuplicateEntry(gallery_id) => {
                write!(formatter, "duplicate download entry: {gallery_id}")
            }
            Self::MissingCurrent(gallery_id) => {
                write!(formatter, "active download entry is missing: {gallery_id}")
            }
            Self::CurrentState { gallery_id, actual } => write!(
                formatter,
                "active download {gallery_id} has state {actual:?} instead of Downloading"
            ),
            Self::UnexpectedDownloading(gallery_id) => {
                write!(formatter, "download {gallery_id} is active outside current")
            }
            Self::DuplicateWaiting(gallery_id) => {
                write!(formatter, "duplicate waiting download: {gallery_id}")
            }
            Self::MissingWaiting(gallery_id) => {
                write!(formatter, "waiting download entry is missing: {gallery_id}")
            }
            Self::WaitingState { gallery_id, actual } => write!(
                formatter,
                "waiting download {gallery_id} has state {actual:?} instead of Waiting"
            ),
            Self::OrphanWaiting(gallery_id) => {
                write!(
                    formatter,
                    "waiting download is absent from FIFO: {gallery_id}"
                )
            }
            Self::DuplicateCommandGalleryId(gallery_id) => {
                write!(
                    formatter,
                    "duplicate command gallery identifier: {gallery_id}"
                )
            }
            Self::MissingStartEntry(gallery_id) => {
                write!(formatter, "download to start is missing: {gallery_id}")
            }
            Self::FinishNotCurrent {
                gallery_id,
                current,
            } => write!(
                formatter,
                "finished download {gallery_id} does not match active download {current:?}"
            ),
        }
    }
}

impl std::error::Error for DownloadQueueError {}

/// Validates and applies one command to a complete download scheduler snapshot.
///
/// Start commands automatically advance an idle FIFO. Stopping or finishing the
/// active task also advances the next waiting task, except [`DownloadCommand::StopAll`].
/// Missing identifiers in range and stop commands are ignored; a single start
/// must reference an existing entry. Duplicate range identifiers are rejected.
/// A finish command must use the active identifier; progress counters belong to
/// the caller.
///
/// # Errors
///
/// Returns [`DownloadQueueError`] when the input snapshot violates single-worker
/// or FIFO invariants, when identifiers are non-positive/duplicated, or when a
/// finish callback does not identify the active task.
pub fn reduce_download_queue(
    snapshot: DownloadQueueSnapshot,
    command: DownloadCommand,
) -> Result<DownloadQueuePlan, DownloadQueueError> {
    validate_snapshot(&snapshot)?;
    let previous_entries = snapshot.entries.clone();
    let mut queue = MutableDownloadQueue {
        entries: snapshot.entries,
        waiting: snapshot.waiting.into(),
        current: snapshot.current,
    };

    let (start_gallery_id, cancel_gallery_id) = match command {
        DownloadCommand::StartOne { gallery_id } => {
            validate_gallery_id(gallery_id)?;
            queue.start_one(gallery_id)?;
            (queue.activate_next()?, None)
        }
        DownloadCommand::StartRange { gallery_ids } => {
            validate_command_gallery_ids(&gallery_ids)?;
            queue.start_range(&gallery_ids);
            (queue.activate_next()?, None)
        }
        DownloadCommand::StartAll => {
            queue.start_all();
            (queue.activate_next()?, None)
        }
        DownloadCommand::ActivateNext => (queue.activate_next()?, None),
        DownloadCommand::StopOne { gallery_id } => {
            validate_gallery_id(gallery_id)?;
            let (stopped, cancel_gallery_id) = queue.stop_one(gallery_id);
            let start_gallery_id = if stopped {
                queue.activate_next()?
            } else {
                None
            };
            (start_gallery_id, cancel_gallery_id)
        }
        DownloadCommand::StopRange { gallery_ids } => {
            validate_command_gallery_ids(&gallery_ids)?;
            let (stopped, cancel_gallery_id) = queue.stop_range(&gallery_ids);
            let start_gallery_id = if stopped {
                queue.activate_next()?
            } else {
                None
            };
            (start_gallery_id, cancel_gallery_id)
        }
        DownloadCommand::StopAll => (None, queue.stop_all()),
        DownloadCommand::Finish { gallery_id, failed } => {
            validate_gallery_id(gallery_id)?;
            queue.finish(gallery_id, failed)?;
            (queue.activate_next()?, None)
        }
    };

    let snapshot = queue.into_snapshot();
    validate_snapshot(&snapshot)?;
    let changes = state_changes(previous_entries, &snapshot.entries);

    Ok(DownloadQueuePlan {
        snapshot,
        changes,
        start_gallery_id,
        cancel_gallery_id,
    })
}

/// Normalizes persisted entries before rebuilding an in-memory queue.
///
/// Waiting and downloading states become [`DownloadState::None`] because neither
/// the FIFO nor its worker survives process death. Entry order and
/// terminal/invalid states are preserved; the recovered queue is idle and empty.
///
/// # Errors
///
/// Returns [`DownloadQueueError`] when an entry identifier is non-positive or
/// duplicated.
pub fn recover_download_queue(
    mut entries: Vec<DownloadEntry>,
) -> Result<DownloadQueuePlan, DownloadQueueError> {
    entry_states(&entries)?;
    let previous_entries = entries.clone();
    for entry in &mut entries {
        entry.state = entry.state.after_process_restart();
    }
    let snapshot = DownloadQueueSnapshot {
        entries,
        waiting: Vec::new(),
        current: None,
    };
    validate_snapshot(&snapshot)?;
    let changes = state_changes(previous_entries, &snapshot.entries);
    Ok(DownloadQueuePlan {
        snapshot,
        changes,
        start_gallery_id: None,
        cancel_gallery_id: None,
    })
}

#[cfg(test)]
mod tests;
