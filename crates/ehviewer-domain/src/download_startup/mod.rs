//! Restart normalization of persisted download states.

use crate::download::DownloadState;

/// Applies the queue's restart rule to one persisted state.
///
/// Waiting and downloading rows become `None` (0); every other raw value,
/// including unknown ones, is returned unchanged.
#[must_use]
pub const fn normalize_state(raw: i32) -> i32 {
    let state = match raw {
        -1 => DownloadState::Invalid,
        0 => DownloadState::None,
        1 => DownloadState::Waiting,
        2 => DownloadState::Downloading,
        3 => DownloadState::Finished,
        4 => DownloadState::Failed,
        _ => return raw,
    };
    match state.after_process_restart() {
        DownloadState::None => 0,
        _ => raw,
    }
}

#[cfg(test)]
mod tests;
