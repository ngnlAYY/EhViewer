//! Which rows of a list a snapshot carries.
//!
//! A snapshot that lists rows is read with the revision of the rows its caller
//! has, 0 for none. It carries only the rows that read differently since then
//! and a [`RowPatch`] that says where they go. The revision handed out folds in
//! how often the locale changed, so that a change of locale, which rewrites
//! the texts of every row, sends the whole list.

use ehviewer_screens::view::{RowChanges, Since};

use super::access::narrow;

/// The bits of a handed out revision that count the model's marks; the ones
/// above count the changes of the locale.
const MARK_BITS: u32 = 48;

/// Where the rows of a snapshot go in the list the caller holds.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct RowPatch {
    /// The revision of the list after the patch, which the next snapshot is
    /// read with.
    pub revision: u64,
    /// How many rows the list has.
    pub total: u32,
    /// `None`: the rows sent are the whole list. Otherwise the row sent at
    /// position `i` is the row at index `at[i]`; the indices ascend, new rows
    /// at the end included. No index: the caller's rows stand.
    pub at: Option<Vec<u32>>,
}

/// The rows the caller of a snapshot holds, under the shell's locale.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    revision: u64,
    locale_changes: u64,
}

impl Held {
    pub(super) const fn new(revision: u64, locale_changes: u64) -> Self {
        Self {
            revision,
            locale_changes,
        }
    }

    /// Whether the caller lacks what a snapshot carries beside the rows and
    /// that last changed at the revision `mark` of `changes`.
    #[must_use]
    pub fn lacks(self, changes: &RowChanges, mark: u64) -> bool {
        let held = self.revision ^ (self.locale_changes << MARK_BITS);
        self.revision >> MARK_BITS != self.locale_changes
            || held == 0
            || held > changes.revision()
            || held < mark
    }

    /// The rows to send of a list of `total` rows whose changes are `changes`,
    /// each made by `row` from its index, and where they go.
    pub fn patch<R>(
        self,
        changes: &RowChanges,
        total: usize,
        row: impl FnMut(usize) -> R,
    ) -> (RowPatch, Vec<R>) {
        let epoch = self.locale_changes << MARK_BITS;
        let since = if self.revision >> MARK_BITS == self.locale_changes {
            changes.since(self.revision ^ epoch)
        } else {
            Since::All
        };
        let (at, rows) = match since {
            Since::Same => (Some(Vec::new()), Vec::new()),
            Since::Rows(mut indices) => {
                indices.retain(|index| *index < total);
                let at = indices.iter().copied().map(narrow).collect();
                (Some(at), indices.into_iter().map(row).collect())
            }
            Since::All => (None, (0..total).map(row).collect()),
        };
        let patch = RowPatch {
            revision: epoch | changes.revision(),
            total: narrow(total),
            at,
        };
        (patch, rows)
    }
}

#[cfg(test)]
mod tests;
