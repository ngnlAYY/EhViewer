//! Merge of backup downloads and labels into the current rows.

use std::collections::{HashMap, HashSet};

use crate::InvalidInput;

/// One backup download.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportDownload {
    /// Gallery identifier; it need not be positive.
    pub gid: i64,
    /// Stored state value, possibly one the application does not know.
    pub state: i32,
    /// When the download was added, in epoch milliseconds.
    pub time: i64,
}

/// One current download.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExistingDownload {
    /// Gallery identifier.
    pub gid: i64,
    /// When the download was added, in epoch milliseconds.
    pub time: i64,
    /// Whether it has a label.
    pub labelled: bool,
    /// Whether history holds its gallery, as it does once the application has
    /// added the download or the user has opened the gallery.
    pub visited: bool,
}

/// A label. The positions of backup labels are ignored.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportLabel {
    /// Label name, compared exactly, without normalization or case folding.
    pub label: String,
    /// Stored position.
    pub position: i32,
}

/// The current rows and the backup rows of one download and label import.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportSnapshot {
    /// Existing downloads, excluded from download additions.
    pub existing: Vec<ExistingDownload>,
    /// Source-ordered backup downloads.
    pub downloads: Vec<ImportDownload>,
    /// Existing label names and positions, never rewritten.
    pub current_labels: Vec<ImportLabel>,
    /// Source-ordered backup labels; old IDs stay with the caller.
    pub labels: Vec<ImportLabel>,
}

/// One surviving download bound to its source slot and identifier.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportDownloadAddition {
    /// First surviving occurrence's source slot.
    pub source_index: usize,
    /// Gallery identifier in that slot.
    pub gid: i64,
    /// `NONE` for waiting and downloading rows; every other state unchanged.
    pub state: i32,
}

/// One current download that takes the label and time of its backup row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportDownloadRestore {
    /// The backup row's source slot.
    pub source_index: usize,
    /// Gallery identifier in that slot.
    pub gid: i64,
}

/// One new label; the caller copies the source row and clears its ID before insertion.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportLabelAddition {
    /// First new name's source slot.
    pub source_index: usize,
    /// Checked append position.
    pub position: i32,
}

/// The downloads and labels an import adds, and the downloads it restores.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Merge {
    /// Source-ordered surviving downloads.
    pub downloads: Vec<ImportDownloadAddition>,
    /// Source-ordered current downloads to restore.
    pub restored: Vec<ImportDownloadRestore>,
    /// Source-ordered new names with contiguous positions.
    pub labels: Vec<ImportLabelAddition>,
}

/// Plans which backup downloads and labels to add, and which current
/// downloads to restore.
///
/// A current download is restored when it has no label, history does not hold
/// its gallery and its backup row was added earlier: it was listed anew after
/// the backup's row without the user adding it, as the import of existing
/// directories does. One without a label since the backup was taken holds the
/// same time and stays, and one the user added again is in history and stays.
///
/// # Errors
/// Returns [`InvalidInput`] when the new label positions would exceed the
/// signed 32-bit range.
pub fn merge(snapshot: &ImportSnapshot) -> Result<Merge, InvalidInput> {
    let mut gids: HashSet<i64> = snapshot.existing.iter().map(|row| row.gid).collect();
    let mut restorable: HashMap<i64, i64> = snapshot
        .existing
        .iter()
        .filter(|row| !row.labelled && !row.visited)
        .map(|row| (row.gid, row.time))
        .collect();
    let restored = snapshot
        .downloads
        .iter()
        .enumerate()
        .filter_map(|(source_index, row)| {
            let listed = restorable.remove(&row.gid)?;
            (row.time < listed).then_some(ImportDownloadRestore {
                source_index,
                gid: row.gid,
            })
        })
        .collect();
    let downloads = snapshot
        .downloads
        .iter()
        .enumerate()
        .filter_map(|(source_index, row)| {
            gids.insert(row.gid).then_some(ImportDownloadAddition {
                source_index,
                gid: row.gid,
                state: crate::download_startup::normalize_state(row.state),
            })
        })
        .collect();
    let mut names: HashSet<&str> = snapshot
        .current_labels
        .iter()
        .map(|label| label.label.as_str())
        .collect();
    let additions: Vec<usize> = snapshot
        .labels
        .iter()
        .enumerate()
        .filter_map(|(index, row)| names.insert(row.label.as_str()).then_some(index))
        .collect();
    let first = (i64::from(
        snapshot
            .current_labels
            .iter()
            .map(|label| label.position)
            .max()
            .unwrap_or(-1),
    ) + 1)
        .max(0);
    // An empty import succeeds even when the existing maximum is i32::MAX.
    let last = first + i64::try_from(additions.len()).map_err(|_| InvalidInput)?;
    if last > i64::from(i32::MAX) + 1 {
        return Err(InvalidInput);
    }
    let labels = additions
        .into_iter()
        .zip(first..)
        .map(|(source_index, position)| {
            Ok(ImportLabelAddition {
                source_index,
                position: i32::try_from(position).map_err(|_| InvalidInput)?,
            })
        })
        .collect::<Result<_, InvalidInput>>()?;
    Ok(Merge {
        downloads,
        restored,
        labels,
    })
}

#[cfg(test)]
mod tests;
