//! Quick-search creation and duplicate checks.
//!
//! A saved name may end in `@progress`, the gallery ID the search resumes
//! after. Progress digits are Unicode decimal digits of any script.

use crate::{
    InvalidInput,
    library::{QuickSearchSnapshot, quick_search_matches},
};

/// Pure creation eligibility, before the UI reads its first visible gallery.
#[must_use]
pub const fn creation_allowed(mode: i32) -> bool {
    mode != 4
}

/// One saved quick search: its query fields and exact persisted name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    /// Query fields.
    pub query: QuickSearchSnapshot,
    /// Exact persisted name.
    pub name: String,
}

/// The result of [`check`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Check {
    /// The captured, wrapping next gallery ID.
    pub next: i64,
    /// Index of the first saved row with the same query and progress.
    pub duplicate: Option<usize>,
}

/// An expected user-input error; the caller picks the localized message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    /// Input becomes empty after trimming whitespace.
    Empty,
    /// The final name, including any suffix, already exists.
    Duplicate,
}

/// The result of [`create`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Created {
    /// A new name and its append position.
    Name {
        /// Final name.
        name: String,
        /// Append position: the number of existing names.
        position: usize,
    },
    /// The input was rejected.
    Rejected(NameError),
}

/// Computes the next progress and the first duplicate saved row.
///
/// # Errors
/// Returns [`InvalidInput`] when the current query may not be saved
/// (see [`creation_allowed`]).
pub fn check(
    current: &QuickSearchSnapshot,
    saved: &[Saved],
    first_gid: i64,
) -> Result<Check, InvalidInput> {
    if !creation_allowed(current.mode) {
        return Err(InvalidInput);
    }
    let next = first_gid.wrapping_add(1);
    let duplicate = saved.iter().position(|row| {
        quick_search_matches(current, Some(&row.query)) && saved_progress(&row.name) == Some(next)
    });
    Ok(Check { next, duplicate })
}

/// Trims `input` of whitespace, appends `@next` when `save_progress` is set,
/// and checks the result against the latest `names`.
#[must_use]
pub fn create(input: &str, save_progress: bool, next: i64, names: &[String]) -> Created {
    let trimmed = input.trim_matches(is_whitespace);
    if trimmed.is_empty() {
        return Created::Rejected(NameError::Empty);
    }
    let name = if save_progress {
        format!("{trimmed}@{next}")
    } else {
        trimmed.to_string()
    };
    if names.contains(&name) {
        return Created::Rejected(NameError::Duplicate);
    }
    Created::Name {
        name,
        position: names.len(),
    }
}

/// The whitespace a name is trimmed with: Unicode's `White_Space` without
/// U+0085, and with U+001C to U+001F.
fn is_whitespace(character: char) -> bool {
    matches!(character, '\u{1c}'..='\u{1f}') || (character.is_whitespace() && character != '\u{85}')
}

/// The gallery ID a saved name resumes after: the progress after its last
/// `@`, an optional sign and at least one decimal digit that fits a signed
/// 64-bit integer.
#[must_use]
pub fn saved_progress(name: &str) -> Option<i64> {
    let (_, text) = name.rsplit_once('@')?;
    crate::comment_display::parse_integer(text)
}

#[cfg(test)]
mod tests;
