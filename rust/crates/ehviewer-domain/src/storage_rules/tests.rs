use super::*;

#[test]
fn retention_is_stable_signed_and_never_subtracts_overflowing_timestamps() {
    let modified = vec![i64::MIN, 10, i64::MAX, 10, -1, 0];
    for (limit, expected) in [
        (2, vec![3, 5, 4, 0]),
        (0, vec![2, 1, 3, 5, 4, 0]),
        (-3, vec![2, 1, 3, 5, 4, 0]),
        (6, vec![]),
        (i32::MAX, vec![]),
    ] {
        assert_eq!(plan(&modified, limit), expected);
    }
    assert_eq!(plan(&[], 0), Vec::<usize>::new());
}

#[test]
fn extreme_timestamps_with_duplicates_keep_file_order() {
    assert_eq!(plan(&[i64::MIN, 10, i64::MAX, 10, 0], 2), vec![3, 4, 0]);
}

#[test]
fn recorded_retention_cases_match() {
    for (case, line) in include_str!("retention_cases.jsonl").lines().enumerate() {
        let value: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(value["operation"], "cleanup", "case {case}");
        let expected: Vec<usize> = serde_json::from_value(value["expected"].clone()).unwrap();
        let modified: Vec<i64> = serde_json::from_value(value["modified"].clone()).unwrap();
        let max_items: i32 = serde_json::from_value(value["maxItems"].clone()).unwrap();
        assert_eq!(plan(&modified, max_items), expected, "case {case}");
    }
}
