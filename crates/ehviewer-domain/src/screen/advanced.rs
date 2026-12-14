//! The advanced settings screen's steps.
//!
//! The log dump, the database export and the import each run once the
//! system picker returns a document, and nothing runs without one; each then
//! says whether it worked. The favourites backup loads the cloud favourites
//! page by page, stores each page as local favourites and shows how many it
//! stored of the total the first page counts, waiting the download delay
//! before each next page. An empty page says there was nothing to back up
//! and ends the backup. The backup ends by saying it worked, also after an
//! empty page, or by showing its failure.
//!
//! The other rows are preferences that `Settings` backs, the language
//! menu and the platform's "open by default" page. Only the backup keeps
//! anything between steps: its count, in the [`State`] the caller owns.

use std::fmt;

/// A favourites page the backup loaded.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page {
    /// The galleries on the page.
    pub count: i32,
    /// The page's per-slot favourite counts.
    pub counts: Vec<i32>,
    /// Whether another page follows.
    pub has_next: bool,
}

/// What happened on the screen, or to an effect the caller ran.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    /// The picker for the log dump closed; `picked` says whether it
    /// returned a document.
    LogPicked {
        /// Whether the picker returned a document.
        picked: bool,
    },
    /// The log dump ended; `succeeded` says whether it worked.
    LogDumped {
        /// Whether the step worked.
        succeeded: bool,
    },
    /// The picker for the export closed.
    ExportPicked {
        /// Whether the picker returned a document.
        picked: bool,
    },
    /// The export ended.
    Exported {
        /// Whether the step worked.
        succeeded: bool,
    },
    /// The picker for the import closed.
    ImportPicked {
        /// Whether the picker returned a document.
        picked: bool,
    },
    /// The import ended.
    Imported {
        /// Whether the step worked.
        succeeded: bool,
    },
    /// The favourites backup row.
    BackupTapped,
    /// A favourites page loaded.
    FavoritesLoaded(Page),
    /// A backup step failed.
    BackupFailed,
}

/// What the caller runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Write the logs to the picked document; report [`Action::LogDumped`].
    DumpLog,
    /// Show where the logs went.
    ShowLogDumped,
    /// Show that the log dump failed.
    ShowLogDumpFailed,
    /// Export the database to the picked document; report
    /// [`Action::Exported`].
    ExportDatabase,
    /// Show where the database went.
    ShowExported,
    /// Show that the export failed.
    ShowExportFailed,
    /// Import the picked document; report [`Action::Imported`].
    ImportDatabase,
    /// Show that the import worked.
    ShowImported,
    /// Show that the document could not be read.
    ShowImportFailed,
    /// Load the first favourites page; report [`Action::FavoritesLoaded`].
    LoadFavorites,
    /// Store the loaded page as local favourites.
    StoreFavorites,
    /// Show `received` of `total`.
    ShowBackupProgress {
        /// The galleries stored so far.
        received: i32,
        /// The favourites the first page counted.
        total: i32,
    },
    /// Wait the download delay.
    WaitDownloadDelay,
    /// Load the page after the loaded one; report
    /// [`Action::FavoritesLoaded`].
    LoadNextFavorites,
    /// Show that there was nothing to back up.
    ShowBackupNothing,
    /// Show that the backup worked.
    ShowBackupSucceeded,
    /// Show that the backup failed.
    ShowBackupFailed,
}

/// Why an action was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A favourites page loaded while no backup runs.
    NoBackup,
    /// A page reported a negative gallery count.
    NegativeCount,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoBackup => "no favourites backup is running",
            Self::NegativeCount => "a favourites page has a negative gallery count",
        })
    }
}

impl std::error::Error for Error {}

/// A running backup's count: the total the first page gave and the galleries
/// stored so far.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Backup {
    total: i32,
    received: i32,
}

/// The screen's state: the running backup, if any.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct State {
    backup: Option<Backup>,
}

impl State {
    /// A new screen, with no backup running.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a favourites backup is running.
    #[must_use]
    pub const fn backup_running(&self) -> bool {
        self.backup.is_some()
    }

    /// Applies one action and returns the effects to run, in order.
    ///
    /// # Errors
    ///
    /// [`Error::NoBackup`] when a page loads without a running backup, and
    /// [`Error::NegativeCount`] when the page counts fewer than no galleries.
    pub fn update(&mut self, action: Action) -> Result<Vec<Effect>, Error> {
        Ok(match action {
            // Without a document nothing runs.
            Action::LogPicked { picked } => picked_step(picked, Effect::DumpLog),
            Action::LogDumped { succeeded } => {
                ended(succeeded, Effect::ShowLogDumped, Effect::ShowLogDumpFailed)
            }
            Action::ExportPicked { picked } => picked_step(picked, Effect::ExportDatabase),
            Action::Exported { succeeded } => {
                ended(succeeded, Effect::ShowExported, Effect::ShowExportFailed)
            }
            Action::ImportPicked { picked } => picked_step(picked, Effect::ImportDatabase),
            Action::Imported { succeeded } => {
                ended(succeeded, Effect::ShowImported, Effect::ShowImportFailed)
            }
            Action::BackupTapped => {
                self.backup = Some(Backup::default());
                vec![Effect::LoadFavorites]
            }
            Action::FavoritesLoaded(page) => self.loaded(&page)?,
            Action::BackupFailed => {
                self.backup = None;
                vec![Effect::ShowBackupFailed]
            }
        })
    }

    /// One loaded page of the backup.
    fn loaded(&mut self, page: &Page) -> Result<Vec<Effect>, Error> {
        let mut backup = self.backup.ok_or(Error::NoBackup)?;
        if page.count < 0 {
            return Err(Error::NegativeCount);
        }
        if page.count == 0 {
            self.backup = None;
            return Ok(vec![Effect::ShowBackupNothing, Effect::ShowBackupSucceeded]);
        }
        // The sums wrap; the first page that counts any sets the total.
        if backup.total == 0 {
            backup.total = page
                .counts
                .iter()
                .fold(0, |sum: i32, count| sum.wrapping_add(*count));
        }
        backup.received = backup.received.wrapping_add(page.count);
        let progress = Effect::ShowBackupProgress {
            received: backup.received,
            total: backup.total,
        };
        Ok(if page.has_next {
            self.backup = Some(backup);
            vec![
                Effect::StoreFavorites,
                progress,
                Effect::WaitDownloadDelay,
                Effect::LoadNextFavorites,
            ]
        } else {
            self.backup = None;
            vec![
                Effect::StoreFavorites,
                progress,
                Effect::ShowBackupSucceeded,
            ]
        })
    }
}

fn picked_step(picked: bool, effect: Effect) -> Vec<Effect> {
    if picked { vec![effect] } else { vec![] }
}

fn ended(succeeded: bool, worked: Effect, failed: Effect) -> Vec<Effect> {
    vec![if succeeded { worked } else { failed }]
}

#[cfg(test)]
mod tests;
