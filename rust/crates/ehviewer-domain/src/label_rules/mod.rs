//! Label equality, membership and list-slot rules.
//!
//! Labels are nullable names compared exactly, without normalization; a
//! missing name is the default, unnamed group. The caller owns IDs, storage and
//! effects and must take fresh snapshots after every suspension.

use crate::InvalidInput;

/// A stored label name, or `None` for the default group.
pub type Label = Option<String>;

/// Why a user-edited name is rejected; `Valid` when it is acceptable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameCheck {
    /// The name can be used.
    Valid,
    /// The text is blank.
    Blank,
    /// The name equals the reserved localized default label.
    Reserved,
    /// A label with this name already exists.
    Duplicate,
}

/// The intent behind a choice in the default-label settings menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefaultChoice {
    /// Ask every time.
    Ask,
    /// Use the default group.
    Default,
    /// Use the label at this slot.
    Label(usize),
}

/// Returns the slot of the first label exactly equal to a non-null `name`.
#[must_use]
pub fn lookup(names: &[Label], name: Option<&str>) -> Option<usize> {
    let name = name?;
    names
        .iter()
        .position(|label| label.as_deref() == Some(name))
}

/// Returns the slot a new label is appended at: the list length, or `None` for
/// a null or already existing name.
#[must_use]
pub fn add(names: &[Label], name: Option<&str>) -> Option<usize> {
    (name.is_some() && lookup(names, name).is_none()).then_some(names.len())
}

/// Whether a download can be assigned to the label: null or existing names can.
#[must_use]
pub fn can_assign(names: &[Label], name: Option<&str>) -> bool {
    name.is_none() || lookup(names, name).is_some()
}

/// Returns every slot whose label equals `name`; a null name matches the
/// default group.
#[must_use]
pub fn matching(names: &[Label], name: Option<&str>) -> Vec<usize> {
    names
        .iter()
        .enumerate()
        .filter(|(_, label)| label.as_deref() == name)
        .map(|(index, _)| index)
        .collect()
}

/// Validates a user-edited name: blank first, then the reserved name, then
/// duplicates.
#[must_use]
pub fn validate_name(names: &[Label], name: &str, blank: bool, reserved: &str) -> NameCheck {
    if blank {
        NameCheck::Blank
    } else if name == reserved {
        NameCheck::Reserved
    } else if lookup(names, Some(name)).is_some() {
        NameCheck::Duplicate
    } else {
        NameCheck::Valid
    }
}

/// Returns the initially selected entry of the settings menu, whose first two
/// entries are "ask" and "default" and whose labels follow: zero without a
/// configured default, otherwise two past the configured label (one when it is
/// not found).
#[must_use]
pub fn default_selection(names: &[Label], name: Option<&str>, has_default: bool) -> usize {
    if has_default {
        lookup(names, name).map_or(1, |slot| slot + 2)
    } else {
        0
    }
}

/// Maps a settings menu entry to its intent.
///
/// # Errors
/// Returns [`InvalidInput`] when `entry` is not one of the `label_count + 2` entries.
pub fn default_choice(entry: i32, label_count: usize) -> Result<DefaultChoice, InvalidInput> {
    let entry = usize::try_from(entry)
        .ok()
        .filter(|&entry| entry <= label_count + 1)
        .ok_or(InvalidInput)?;
    Ok(match entry {
        0 => DefaultChoice::Ask,
        1 => DefaultChoice::Default,
        _ => DefaultChoice::Label(entry - 2),
    })
}

#[cfg(test)]
mod tests;
