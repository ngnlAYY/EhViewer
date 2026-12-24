//! What the list screens' surfaces show of the check for newer versions.

use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::version_check::{Outcome, Progress};

use super::access::{format_one, narrow, text};

/// The running check for newer versions.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct VersionCheckSnapshot {
    /// How many galleries were asked about, of how many.
    pub text: String,
    /// How far the check has come, from zero to one.
    pub fraction: f32,
}

/// The mark of a gallery that has a newer version, for a screen reader.
pub(super) fn mark(catalog: Catalog, newer: bool) -> Option<String> {
    newer.then(|| text(catalog, Str::NewerVersionMark))
}

pub(super) fn snapshot(catalog: Catalog, progress: Progress) -> VersionCheckSnapshot {
    let number = |count: usize| Arg::Int(i64::from(narrow(count)));
    #[allow(
        clippy::cast_precision_loss,
        reason = "a list of galleries is far below the float's exact range"
    )]
    let fraction = if progress.total == 0 {
        0.0
    } else {
        (progress.done as f32 / progress.total as f32).clamp(0.0, 1.0)
    };
    VersionCheckSnapshot {
        text: catalog
            .format(
                Str::CheckingNewerVersions,
                &[number(progress.done), number(progress.total)],
            )
            .unwrap_or_default(),
        fraction,
    }
}

/// What a check that is over says.
pub(super) fn notice(catalog: Catalog, outcome: &Outcome) -> String {
    let number = |count: usize| Arg::Int(i64::from(narrow(count)));
    match outcome {
        Outcome::Found { newer, checked } => catalog
            .format(Str::NewerVersionsFound, &[number(*newer), number(*checked)])
            .unwrap_or_default(),
        Outcome::Failed(failure) => format_one(
            catalog,
            Str::NewerVersionsCheckFailed,
            Arg::Text(&failure.text(catalog)),
        ),
    }
}

#[cfg(test)]
mod tests;
