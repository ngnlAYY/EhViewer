use super::normalize_state;

#[test]
fn only_waiting_and_downloading_rows_become_none() {
    let mut values: Vec<i32> = (-1000..1000).collect();
    values.extend([i32::MIN, i32::MAX]);
    for value in values {
        let expected = if value == 1 || value == 2 { 0 } else { value };
        assert_eq!(normalize_state(value), expected, "{value}");
    }
}

#[test]
fn normalizing_twice_changes_nothing() {
    for value in [-1, 0, 1, 2, 3, 4, 5, i32::MIN, i32::MAX] {
        assert_eq!(
            normalize_state(normalize_state(value)),
            normalize_state(value)
        );
    }
}
