//! The surface of the update dialog the downloads and the detail screen
//! share.

use std::sync::Arc;

use ehviewer_domain::gallery_versions::{FullReason, Reuse};
use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::gallery_update::{Inputs, State, View};

use super::access::{Access, format_one, narrow, text};
use super::shell::Shell;

/// The update dialog as it shows.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct UpdateDialogSnapshot {
    /// The dialog's title.
    pub title: String,
    /// What it says: that it checks, the verdict, or the failure.
    pub message: String,
    /// Whether the check runs, which a spinner shows.
    pub checking: bool,
    /// The text of the box that deletes the earlier version; `None` shows no
    /// box, while nothing is offered.
    pub delete_text: Option<String>,
    /// Whether the box is checked.
    pub delete_earlier: bool,
    /// The confirm button's text; `None` while nothing is offered.
    pub confirm_text: Option<String>,
}

/// The inputs of the update dialog of one entry. An entry without a dialog
/// ignores them. The dialog is opened by the screen's handle.
#[derive(uniffi::Object)]
pub struct EntryUpdate {
    access: Access,
}

impl EntryUpdate {
    fn write(&self, input: impl FnOnce(&mut Inputs<'_>)) {
        self.access.write_model(|model| {
            if let Some(mut update) = model.gallery_update() {
                input(&mut update);
            }
        });
    }
}

#[uniffi::export]
#[allow(
    clippy::redundant_closure_for_method_calls,
    reason = "a method path fixes the lifetime of the inputs, which the closure leaves open"
)]
impl EntryUpdate {
    /// The update dialog of entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// The box to delete the earlier version was set.
    pub fn set_delete(&self, delete: bool) {
        self.write(|update| update.set_delete(delete));
    }

    /// The confirm button was pressed: the dialog closes and the newer
    /// version's download starts, which the entry's action sheet asks about as
    /// any download.
    pub fn confirm(&self) {
        self.write(|update| update.confirm());
    }

    /// The dialog was cancelled or dismissed: its work stops.
    pub fn dismiss(&self) {
        self.write(|update| update.dismiss());
    }
}

/// What a verdict says; numbers only when every page was compared.
pub(super) fn verdict(catalog: Catalog, reuse: Reuse) -> String {
    let number = |count: usize| Arg::Int(i64::from(narrow(count)));
    match reuse {
        Reuse::Incremental {
            shared,
            pages,
            exact: true,
        } => catalog
            .format(
                Str::UpdatePagesShared,
                &[
                    number(shared),
                    number(pages),
                    number(pages.saturating_sub(shared)),
                ],
            )
            .unwrap_or_default(),
        Reuse::Incremental { exact: false, .. } => text(catalog, Str::UpdatePagesKept),
        Reuse::Full { pages, reason } => format_one(
            catalog,
            match reason {
                FullReason::NothingShared => Str::UpdatePagesNoneShared,
                FullReason::NothingStored => Str::UpdatePagesNoneStored,
                FullReason::NoOriginal => Str::UpdatePagesNoOriginal,
            },
            number(pages),
        ),
    }
}

pub(super) fn dialog(catalog: Catalog, view: &View) -> UpdateDialogSnapshot {
    let (message, confirm) = match &view.state {
        State::Checking => (text(catalog, Str::UpdateChecking), None),
        State::Offered(Ok(reuse)) => (
            verdict(catalog, *reuse),
            Some(match reuse {
                Reuse::Incremental { .. } => Str::UpdateConfirmIncremental,
                Reuse::Full { .. } => Str::UpdateConfirmFull,
            }),
        ),
        State::Offered(Err(failure)) => (
            format_one(
                catalog,
                Str::UpdateCheckFailed,
                Arg::Text(&failure.text(catalog)),
            ),
            Some(Str::DownloadUpdate),
        ),
        State::Failed(failure) => (failure.text(catalog), None),
    };
    UpdateDialogSnapshot {
        title: text(catalog, Str::UpdateDialogTitle),
        message,
        checking: view.state == State::Checking,
        delete_text: confirm.map(|_| text(catalog, Str::UpdateDeleteEarlier)),
        delete_earlier: view.delete,
        confirm_text: confirm.map(|key| text(catalog, key)),
    }
}

#[cfg(test)]
mod tests;
