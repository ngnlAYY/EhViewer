//! The surface of the screen that resolves a link to a page of a gallery.

use std::sync::Arc;

use ehviewer_i18n::Str;
use ehviewer_screens::progress::{Problem, ProgressModel};

use super::access::{Access, text};
use super::shell::Shell;

/// What the progress screen shows.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ProgressSnapshot {
    /// The error a tap retries, in the shell's locale; `None` shows the
    /// spinner.
    pub error: Option<String>,
}

/// The handle of the entry of a progress screen. The screen asks the site for
/// the gallery's token and replaces itself with the gallery's detail; a tap on
/// its error asks again.
#[derive(uniffi::Object)]
pub struct ProgressScreen {
    access: Access,
}

#[uniffi::export]
impl ProgressScreen {
    /// The handle of the progress screen at entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// The screen as it is now; `None` once the entry left the stack.
    #[must_use]
    pub fn snapshot(&self) -> Option<ProgressSnapshot> {
        self.access
            .snapshot_with(|model: &ProgressModel, catalog, _| ProgressSnapshot {
                error: model.view().error.map(|problem| match problem {
                    Problem::InvalidLink => text(catalog, Str::ErrorSomethingWrongHappened),
                    Problem::Failed(failure) => failure.text(catalog),
                }),
            })
    }

    /// The shown error was tapped: asks again.
    pub fn retry(&self) {
        let _ = self.access.write::<ProgressModel, _>(ProgressModel::retry);
    }
}

#[cfg(test)]
mod tests;
