//! Merge of backup downloads and labels into the current rows; the caller owns storage.

use std::collections::HashSet;

use crate::InvalidInput;

/// Portable facts of one backup download.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportDownload {
    /// Signed gallery identifier; no positivity constraint.
    pub gid: i64,
    /// Arbitrary signed state, retaining unknown nonvolatile values.
    pub state: i32,
}

/// Label snapshot; imported positions are intentionally ignored.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportLabel {
    /// Label name, compared exactly, without normalization or case folding.
    pub label: String,
    /// Signed persisted position.
    pub position: i32,
}

/// The current rows and the backup rows of one download and label import.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportSnapshot {
    /// Existing identifiers excluded from download additions.
    pub existing_gids: Vec<i64>,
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
    /// Echoed identifier for snapshot validation.
    pub gid: i64,
    /// `NONE` for waiting and downloading rows; every other state unchanged.
    pub state: i32,
}

/// One new label; the caller copies the source row and clears its ID before insertion.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportLabelAddition {
    /// First new name's source slot.
    pub source_index: usize,
    /// Checked append position.
    pub position: i32,
}

/// The downloads and labels an import adds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Merge {
    /// Source-ordered surviving downloads.
    pub downloads: Vec<ImportDownloadAddition>,
    /// Source-ordered new names with contiguous positions.
    pub labels: Vec<ImportLabelAddition>,
}

/// Merges the backup into the current rows atomically without mutating either.
///
/// # Errors
/// Returns [`InvalidInput`] when the new label positions would exceed the
/// signed 32-bit range; no partial merge is produced.
pub fn merge(snapshot: &ImportSnapshot) -> Result<Merge, InvalidInput> {
    let mut gids: HashSet<i64> = snapshot.existing_gids.iter().copied().collect();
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
    Ok(Merge { downloads, labels })
}

#[cfg(test)]
mod tests;
