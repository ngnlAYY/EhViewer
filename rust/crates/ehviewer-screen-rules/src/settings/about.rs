//! The about screen's update steps and the new version dialog it shares
//! with the startup check.
//!
//! The check for updates row checks now, whatever the interval; a found
//! release is offered, otherwise a snackbar says the app is up to date. An
//! accepted release backs the database up first when the preference says so,
//! then downloads and installs the package. A failure anywhere in those steps
//! shows the failure snackbar; a dismissed dialog ends them quietly. The check
//! itself (`crate::update_policy`) and the other rows, which are preferences
//! that `Settings` backs, are not this module's. The screen keeps nothing
//! between steps, so each answer depends only on the facts its action carries.

/// What happened on the screen, or to an effect the caller ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The check for updates row.
    CheckTapped,
    /// A check ended.
    CheckFinished {
        /// Whether the check found a release.
        found: bool,
    },
    /// The user accepted the release.
    UpdateConfirmed {
        /// The backup preference: whether to back the database up first.
        backup: bool,
    },
    /// A step failed.
    Failed,
}

/// What the caller runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Check for a release whatever the interval; report `CheckFinished`.
    CheckForUpdate,
    /// Show the release and ask whether to download it; report
    /// `UpdateConfirmed` if so.
    ConfirmUpdate,
    /// Show that the app is up to date.
    ShowLatest,
    /// Show the failure.
    ShowFailed,
    /// Export the database next to the downloads.
    BackupDatabase,
    /// Download the release's package.
    DownloadUpdate,
    /// Install the downloaded package.
    InstallUpdate,
}

/// The effects the caller runs for one action, in order.
#[must_use]
pub fn update(action: Action) -> Vec<Effect> {
    use Effect::{
        BackupDatabase, CheckForUpdate, ConfirmUpdate, DownloadUpdate, InstallUpdate, ShowFailed,
        ShowLatest,
    };
    match action {
        Action::CheckTapped => vec![CheckForUpdate],
        Action::CheckFinished { found: true } => vec![ConfirmUpdate],
        Action::CheckFinished { found: false } => vec![ShowLatest],
        Action::UpdateConfirmed { backup } => backup
            .then_some(BackupDatabase)
            .into_iter()
            .chain([DownloadUpdate, InstallUpdate])
            .collect(),
        Action::Failed => vec![ShowFailed],
    }
}

#[cfg(test)]
mod tests;
