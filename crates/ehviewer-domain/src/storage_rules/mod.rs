//! Stale-file retention plans.

/// Keeps the newest files and returns the indices to delete.
///
/// `modified` holds the platform modification timestamps, aligned with the
/// file array. Indices are ordered newest first among the deleted files, ties
/// keep file order, and a non-positive `max_items` deletes every file.
#[must_use]
#[allow(
    clippy::cast_sign_loss,
    reason = "negative retention counts are clamped before conversion"
)]
pub fn plan(modified: &[i64], max_items: i32) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..modified.len()).collect();
    indices.sort_by(|&left, &right| modified[right].cmp(&modified[left]));
    indices.split_off(indices.len().min(max_items.max(0) as usize))
}

#[cfg(test)]
mod tests;
