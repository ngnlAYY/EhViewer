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
    let positions = quick_search_import_positions(&[], &names(&["one", "two", "three"]), i32::MAX);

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
