//! List movement and local position changes, independent of UI rows and SQL positions.

use crate::InvalidInput;

/// Maximum rows in one list.
pub const MAX_ITEMS: usize = 100_000;

/// Rows whose stored position changes; callers apply it only after checking it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reindex {
    /// Stable source slots to update.
    pub indices: Vec<i32>,
    /// Corresponding new position values.
    pub positions: Vec<i32>,
}

/// Shared suffix rule used by labels and quick searches: every row after the
/// deleted slot moves up by one position.
///
/// # Errors
/// Returns [`InvalidInput`] for an invalid slot or more than [`MAX_ITEMS`] rows.
pub fn delete_positions(positions: &[i32], removed: i32) -> Result<Reindex, InvalidInput> {
    if positions.len() > MAX_ITEMS || !usize::try_from(removed).is_ok_and(|i| i < positions.len()) {
        return Err(InvalidInput);
    }
    let (indices, positions) = positions
        .iter()
        .zip(0_i32..)
        .filter(|(_, i)| *i > removed)
        .map(|(position, i)| (i, position.wrapping_sub(1)))
        .unzip();
    Ok(Reindex { indices, positions })
}

/// Reindexes only the interval between the original and final drag slots.
///
/// `from` is minus one for an inactive drag. An inactive drag and a return to
/// the starting slot change nothing.
///
/// # Errors
/// Returns [`InvalidInput`] for a row count outside `0..=MAX_ITEMS` or slots
/// outside the rows.
pub fn finish_drag(count: i32, from: i32, to: i32) -> Result<Reindex, InvalidInput> {
    check_count(count)?;
    if from == -1 || from == to {
        return Ok(Reindex::default());
    }
    if !(0..count).contains(&from) || !(0..count).contains(&to) {
        return Err(InvalidInput);
    }
    let indices: Vec<i32> = (from.min(to)..=from.max(to)).collect();
    Ok(Reindex {
        positions: indices.clone(),
        indices,
    })
}

fn check_count(count: i32) -> Result<(), InvalidInput> {
    if usize::try_from(count).is_ok_and(|n| n <= MAX_ITEMS) {
        Ok(())
    } else {
        Err(InvalidInput)
    }
}

#[cfg(test)]
mod tests;
