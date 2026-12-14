//! Rules around library persistence.
//!
//! The caller owns the database, paging, URL builders, dialogs, HTTP and model
//! mutation. This module owns full-text query shaping, `QuickSearch` equality and
//! import planning, and local favorite action planning over sanitized snapshots.

use std::collections::HashSet;

use crate::InvalidInput;

const NOT_FAVORITED: i32 = -2;
const LOCAL_FAVORITED: i32 = -1;

/// Shapes the prefix-and-suffix wildcard full-text query for a raw search text.
#[must_use]
pub fn database_search_query(keyword: &str) -> String {
    format!("*{keyword}*")
}

/// Portable fields participating in `QuickSearch` duplicate detection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickSearchSnapshot {
    /// Gallery-list mode discriminator.
    pub mode: i32,
    /// Category bit mask.
    pub category: i32,
    /// Optional query text.
    pub keyword: Option<String>,
    /// Advanced-search bit mask.
    pub advanced_search: i32,
    /// Minimum-rating filter.
    pub minimum_rating: i32,
    /// First page bound.
    pub page_from: i32,
    /// Last page bound.
    pub page_to: i32,
}

/// Compares exactly the seven portable fields during a batched creation preflight.
#[must_use]
pub fn quick_search_matches(
    current: &QuickSearchSnapshot,
    saved: Option<&QuickSearchSnapshot>,
) -> bool {
    saved == Some(current)
}

/// Plans exact-name deduplication and contiguous reindexing for one
/// `QuickSearch` import.
///
/// `current_names` are the exact names already present in the current database,
/// `imported_names` the exact names read from the imported database in source
/// order, and `current_count` the current row count, a signed 32-bit value.
/// Names are user-authored values and must never be included in errors or logs.
///
/// The result has one entry per imported name, at the same index. `None` skips
/// that row. `Some(position)` tells the caller to clear the source row ID and
/// insert the row at `position`.
///
/// Only names present in `current_names` are excluded. Accepted imported names
/// are deliberately not added to that set, so duplicates within the imported
/// source remain present and retain source order. Position increments use signed
/// 32-bit wrapping arithmetic.
#[must_use]
pub fn quick_search_import_positions(
    current_names: &[String],
    imported_names: &[String],
    current_count: i32,
) -> Vec<Option<i32>> {
    let current_names: HashSet<&str> = current_names.iter().map(String::as_str).collect();
    let mut next_position = current_count;
    imported_names
        .iter()
        .map(|name| {
            if current_names.contains(name.as_str()) {
                None
            } else {
                let position = next_position;
                next_position = next_position.wrapping_add(1);
                Some(position)
            }
        })
        .collect()
}

/// The effect selected before the database or HTTP is touched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalFavoriteAction {
    /// Remove the current remote favorite.
    RemoveCloud,
    /// Remove the local favorite row.
    RemoveLocal,
    /// Add a local favorite row.
    AddLocal,
    /// Set the requested remote favorite slot.
    SetCloud,
}

/// Complete favorite mutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalFavoriteMutation {
    /// Single effect selected before mutation.
    pub action: LocalFavoriteAction,
    /// Favorite slot projected after the effect.
    pub next_favorite_slot: i32,
    /// Remote slot supplied only for [`LocalFavoriteAction::SetCloud`].
    pub cloud_slot: Option<i32>,
    /// Whether the gallery counts as added after the effect.
    pub added: bool,
}

/// Plans exactly one local/cloud favorite transition.
///
/// `requested_slot` is the requested local/cloud slot: `-2` (none), `-1`
/// (local), or `0..=9` (cloud). `current_slot` is the current slot, in the same
/// value space. `local_favorited` is whether the gallery currently has a local
/// row.
///
/// # Errors
///
/// Returns [`InvalidInput`] when the requested slot is outside `-2`, `-1`,
/// or `0..=9`.
pub fn plan_local_favorite_mutation(
    requested_slot: i32,
    current_slot: i32,
    local_favorited: bool,
) -> Result<LocalFavoriteMutation, InvalidInput> {
    let plan = match requested_slot {
        NOT_FAVORITED if current_slot > LOCAL_FAVORITED => LocalFavoriteMutation {
            action: LocalFavoriteAction::RemoveCloud,
            next_favorite_slot: if local_favorited {
                LOCAL_FAVORITED
            } else {
                NOT_FAVORITED
            },
            cloud_slot: None,
            added: false,
        },
        NOT_FAVORITED => LocalFavoriteMutation {
            action: LocalFavoriteAction::RemoveLocal,
            next_favorite_slot: NOT_FAVORITED,
            cloud_slot: None,
            added: false,
        },
        LOCAL_FAVORITED => LocalFavoriteMutation {
            action: if local_favorited {
                LocalFavoriteAction::RemoveLocal
            } else {
                LocalFavoriteAction::AddLocal
            },
            next_favorite_slot: match current_slot {
                NOT_FAVORITED => LOCAL_FAVORITED,
                LOCAL_FAVORITED => NOT_FAVORITED,
                slot => slot,
            },
            cloud_slot: None,
            added: !local_favorited,
        },
        slot @ 0..=9 => LocalFavoriteMutation {
            action: LocalFavoriteAction::SetCloud,
            next_favorite_slot: slot,
            cloud_slot: Some(slot),
            added: true,
        },
        _ => return Err(InvalidInput),
    };
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::{
        LocalFavoriteAction, database_search_query, plan_local_favorite_mutation,
        quick_search_import_positions,
    };

    #[test]
    fn shapes_history_and_local_favorite_fts_queries() {
        assert_eq!(database_search_query("artist name"), "*artist name*");
    }

    #[test]
    fn quick_search_import_compares_only_exact_current_names() {
        let positions = quick_search_import_positions(
            &names(&["same", "Case", ""]),
            &names(&["same", "SAME", "new", "new", "", "Case"]),
            3,
        );

        assert_eq!(positions, vec![None, Some(3), Some(4), Some(5), None, None]);
    }

    #[test]
    fn quick_search_import_positions_wrap_at_i32_max() {
        let positions =
            quick_search_import_positions(&[], &names(&["one", "two", "three"]), i32::MAX);

        assert_eq!(
            positions,
            vec![Some(i32::MAX), Some(i32::MIN), Some(i32::MIN + 1)]
        );
    }

    #[test]
    fn quick_search_import_skips_current_names_and_keeps_imported_duplicates() {
        assert_eq!(
            quick_search_import_positions(&names(&["same"]), &names(&["same", "new", "new"]), 1),
            vec![None, Some(1), Some(2)]
        );
    }

    #[test]
    fn plans_local_cloud_add_remove_and_toggle_transitions() {
        let remove_cloud = plan(-2, 3, true);
        assert_eq!(remove_cloud.action, LocalFavoriteAction::RemoveCloud);
        assert_eq!(remove_cloud.next_favorite_slot, -1);

        let remove_cloud_without_local = plan(-2, 3, false);
        assert_eq!(
            remove_cloud_without_local.action,
            LocalFavoriteAction::RemoveCloud
        );
        assert_eq!(remove_cloud_without_local.next_favorite_slot, -2);

        let remove_absent_local = plan(-2, -2, false);
        assert_eq!(remove_absent_local.action, LocalFavoriteAction::RemoveLocal);
        assert_eq!(remove_absent_local.next_favorite_slot, -2);

        let remove_local = plan(-1, -1, true);
        assert_eq!(remove_local.action, LocalFavoriteAction::RemoveLocal);
        assert_eq!(remove_local.next_favorite_slot, -2);
        assert!(!remove_local.added);

        let add_only_local = plan(-1, -2, false);
        assert_eq!(add_only_local.action, LocalFavoriteAction::AddLocal);
        assert_eq!(add_only_local.next_favorite_slot, -1);

        let add_local_beside_cloud = plan(-1, 4, false);
        assert_eq!(add_local_beside_cloud.action, LocalFavoriteAction::AddLocal);
        assert_eq!(add_local_beside_cloud.next_favorite_slot, 4);
        assert!(add_local_beside_cloud.added);

        let set_cloud = plan(7, -2, false);
        assert_eq!(set_cloud.action, LocalFavoriteAction::SetCloud);
        assert_eq!(set_cloud.cloud_slot, Some(7));
    }

    #[test]
    fn rejects_invalid_favorite_slots_before_effects() {
        assert!(plan_local_favorite_mutation(10, -2, false).is_err());
    }

    fn names(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    fn plan(
        requested_slot: i32,
        current_slot: i32,
        local_favorited: bool,
    ) -> super::LocalFavoriteMutation {
        plan_local_favorite_mutation(requested_slot, current_slot, local_favorited)
            .expect("valid favorite transition")
    }
}
