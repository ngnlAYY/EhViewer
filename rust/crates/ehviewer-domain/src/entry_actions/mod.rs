//! Download and favourite entry decisions.
//!
//! Before galleries download they are split into those already in the
//! download list and new ones, and the default label decides whether the new
//! ones start at once or ask for a label. A favourite change either has its
//! slot decided or asks for one in a menu whose rows are mapped back to
//! slots here. Permissions, settings, dialogs and effects stay with the
//! caller.

use crate::InvalidInput;

/// The stored favourite slot of a gallery that is not a favourite.
pub const NOT_FAVORITED: i32 = -2;
/// The stored favourite slot of a local favourite.
pub const LOCAL_FAVORITED: i32 = -1;

/// Where a favourite lives.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Slot {
    /// The local favourites.
    Local,
    /// One of the site's ten cloud categories, `0..=9`.
    Cloud(u8),
}

impl Slot {
    /// The slot the number names: `-1` for the local favourites and `0..=9`
    /// for a cloud category. `-2`, which means no slot, and every other number
    /// name none.
    #[must_use]
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            LOCAL_FAVORITED => Some(Self::Local),
            0..=9 => u8::try_from(id).ok().map(Self::Cloud),
            _ => None,
        }
    }

    /// The slot's number.
    #[must_use]
    pub fn id(self) -> i32 {
        match self {
            Self::Local => LOCAL_FAVORITED,
            Self::Cloud(index) => i32::from(index),
        }
    }
}

/// Galleries split by whether the download list already holds them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Partition {
    /// Positions of the galleries already listed, in their original order.
    pub existing: Vec<usize>,
    /// Positions of the new galleries, in their original order.
    pub new: Vec<usize>,
}

/// Splits galleries into listed and new ones, keeping each group's order.
/// `listed[i]` says whether the gallery at position `i` is already in the
/// download list; a gallery selected twice appears twice.
#[must_use]
pub fn partition(listed: &[bool]) -> Partition {
    let (existing, new) = (0..listed.len()).partition(|&position| listed[position]);
    Partition { existing, new }
}

/// What the default label says about a download.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DefaultLabel {
    /// No default is set.
    Unset,
    /// The default is to start without a label.
    Unlabeled,
    /// The default is a label, which may have been deleted.
    Label {
        /// Whether the label still exists.
        exists: bool,
    },
}

/// How new downloads pick their label.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Start {
    /// Ask which label to use.
    Ask,
    /// Start in the default label.
    Default,
    /// Start without a label.
    Unlabeled,
}

/// Decides how new downloads pick their label.
///
/// A forced download starts without a label. Otherwise a usable default
/// starts them in it (the default of no label, or a label that exists), and
/// when there are no labels to pick from they start without one. In every
/// other case the label is asked for.
#[must_use]
pub fn default_start(force: bool, default: DefaultLabel, has_labels: bool) -> Start {
    let usable = !force
        && match default {
            DefaultLabel::Unset => false,
            DefaultLabel::Unlabeled => true,
            DefaultLabel::Label { exists } => exists,
        };
    if usable {
        Start::Default
    } else if force || !has_labels {
        Start::Unlabeled
    } else {
        Start::Ask
    }
}

/// How a favourite change finds its slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FavoriteEntry {
    /// The slot decided; nothing is asked. `None` removes the favourite.
    Decided(Option<Slot>),
    /// Ask where to put the gallery.
    Ask {
        /// Whether the menu offers removing the favourite.
        remove_row: bool,
        /// Whether to load the gallery's note first.
        fetch_note: bool,
    },
}

/// Decides how a favourite change finds its slot.
///
/// `current` is where the gallery is a favourite now (`None` when it is
/// not) and `default` is the slot the user always picks (`None` to ask).
/// Signed out, only the local favourites exist. A favourite is removed when
/// the change is not asked about; otherwise the default slot applies. The
/// note is loaded first for a cloud favourite whose note is missing.
#[must_use]
pub fn favorite_entry(
    signed_in: bool,
    current: Option<Slot>,
    default: Option<Slot>,
    note_missing: bool,
) -> FavoriteEntry {
    if !signed_in {
        return FavoriteEntry::Decided(Some(Slot::Local));
    }
    match default {
        None => FavoriteEntry::Ask {
            remove_row: current.is_some(),
            fetch_note: matches!(current, Some(Slot::Cloud(_))) && note_missing,
        },
        Some(_) if current.is_some() => FavoriteEntry::Decided(None),
        Some(slot) => FavoriteEntry::Decided(Some(slot)),
    }
}

/// Maps the row picked in the favourite menu to a slot.
///
/// The menu lists the optional remove row (which gives `None`), the local
/// favourites and the ten cloud categories.
///
/// # Errors
/// Returns [`InvalidInput`] when `row` is outside the menu.
pub fn favorite_selection(row: usize, remove_row: bool) -> Result<Option<Slot>, InvalidInput> {
    let row = if remove_row {
        match row {
            0 => return Ok(None),
            _ => row - 1,
        }
    } else {
        row
    };
    match row {
        0 => Ok(Some(Slot::Local)),
        1..=10 => u8::try_from(row - 1)
            .map(|index| Some(Slot::Cloud(index)))
            .map_err(|_| InvalidInput),
        _ => Err(InvalidInput),
    }
}

/// Maps the row picked in the label menu to a label: row `0` is the default
/// (`None`) and row `n` is the label at position `n - 1`.
///
/// # Errors
/// Returns [`InvalidInput`] when `row` is beyond `labels`.
pub fn label_selection(row: usize, labels: usize) -> Result<Option<usize>, InvalidInput> {
    if row > labels {
        return Err(InvalidInput);
    }
    Ok(row.checked_sub(1))
}

#[cfg(test)]
mod tests;
