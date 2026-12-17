//! Choices for favourites that cross the local and cloud stores.
//!
//! Deleting or moving the selected galleries of a favourites list is one
//! action that depends on the list's category and, for a move, the
//! destination; the destination menu's rows map to categories here. HTTP, the
//! database and the refresh stay with the caller.

use crate::InvalidInput;
use crate::entry_actions::Slot;

/// A favourites category, as the site numbers it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum Category {
    /// The local favourites.
    Local,
    /// Every cloud favourite.
    All,
    /// One of the site's ten cloud categories, `0..=9`.
    Cloud(u8),
}

impl Category {
    /// The category the number names: `-2` for the local favourites, `-1`
    /// for every cloud favourite and `0..=9` for a cloud category.
    #[must_use]
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            -2 => Some(Self::Local),
            -1 => Some(Self::All),
            0..=9 => u8::try_from(id).ok().map(Self::Cloud),
            _ => None,
        }
    }

    /// The category's number.
    #[must_use]
    pub fn id(self) -> i32 {
        match self {
            Self::Local => -2,
            Self::All => -1,
            Self::Cloud(index) => i32::from(index),
        }
    }
}

/// What a batch does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// Same source and destination: no work and no refresh.
    None,
    /// Delete only the local records.
    DeleteLocal,
    /// Delete the cloud records with the bulk request.
    DeleteCloud,
    /// Upload every record first, then remove the local records once all of
    /// them succeeded.
    UploadThenRemoveLocal,
    /// Save a local copy and keep the cloud records.
    SaveLocal,
    /// Move between cloud categories.
    MoveCloud,
}

/// A batch's action and whether the list reloads afterwards.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Plan {
    /// What to run.
    pub action: Action,
    /// Whether the list reloads once the action ran.
    pub refresh: bool,
}

impl Plan {
    fn of(action: Action) -> Self {
        Self {
            action,
            refresh: action != Action::None,
        }
    }
}

/// Plans deleting the selection from a list of `source`: the local records
/// for the local favourites, the cloud records for any cloud list.
#[must_use]
pub fn delete(source: Category) -> Plan {
    Plan::of(if source == Category::Local {
        Action::DeleteLocal
    } else {
        Action::DeleteCloud
    })
}

/// Plans moving the selection from a list of `source` to `destination`.
///
/// # Errors
/// Returns [`InvalidInput`] when `destination` is every cloud favourite,
/// which is not a place to move to.
pub fn move_to(source: Category, destination: Category) -> Result<Plan, InvalidInput> {
    if destination == Category::All {
        return Err(InvalidInput);
    }
    Ok(Plan::of(if source == destination {
        Action::None
    } else if source == Category::Local {
        Action::UploadThenRemoveLocal
    } else if destination == Category::Local {
        Action::SaveLocal
    } else {
        Action::MoveCloud
    }))
}

/// Maps the row picked in the destination menu to a category: row `0` is
/// the local favourites and row `n` the cloud category `n - 1`. `rows` is
/// the number of rows the menu shows, from the local row alone to all
/// eleven.
///
/// # Errors
/// Returns [`InvalidInput`] when `rows` is not `1..=11` or `row` is not
/// one of them.
pub fn destination(row: usize, rows: usize) -> Result<Category, InvalidInput> {
    if !(1..=11).contains(&rows) || row >= rows {
        return Err(InvalidInput);
    }
    match row {
        0 => Ok(Category::Local),
        n => u8::try_from(n - 1)
            .map(Category::Cloud)
            .map_err(|_| InvalidInput),
    }
}

/// Whether a gallery listed with this favourite slot should be looked up in
/// the local favourites. A gallery the site does not list as a favourite
/// (`None`) may still be a local one; when it is, its slot becomes
/// [`Slot::Local`].
#[must_use]
pub fn needs_local_overlay(slot: Option<Slot>) -> bool {
    slot.is_none()
}

#[cfg(test)]
mod tests;
