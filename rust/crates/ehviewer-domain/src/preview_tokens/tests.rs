use super::*;
use std::collections::BTreeMap;

fn previews(rows: &[(i32, &str)]) -> Vec<PreviewToken> {
    rows.iter()
        .map(|(position, token)| PreviewToken {
            position: *position,
            p_token: (*token).into(),
        })
        .collect()
}
fn apply(preview_index: i32, rows: &[(i32, &str)]) -> Result<PageUpdate, InvalidInput> {
    apply_page(preview_index, &previews(rows))
}
fn update(preview_per_page: i32, updates: Vec<usize>) -> PageUpdate {
    PageUpdate {
        preview_per_page,
        updates,
    }
}

#[test]
fn first_page_size_and_empty_nonzero_failure() {
    assert_eq!(apply(0, &[]), Ok(update(0, vec![])));
    assert_eq!(apply(0, &[(123, ""), (-4, "x")]), Ok(update(2, vec![1])));
    for index in [-1, 1, i32::MIN, i32::MAX] {
        assert_eq!(apply(index, &[]), Err(InvalidInput));
    }
}

#[test]
fn signed_division_truncates_and_wraps() {
    for (position, preview_index, expected) in [
        (40, 2, 20),
        (-7, 2, -3),
        (7, -2, -3),
        (-7, -2, 3),
        (i32::MIN, -1, i32::MIN),
        (i32::MAX, 1, i32::MAX),
    ] {
        assert_eq!(
            apply(preview_index, &[(position, "a")]),
            Ok(update(expected, vec![0]))
        );
    }
    for index in [i32::MIN, -7, 0, 7, i32::MAX] {
        for size in [i32::MIN, -1, 0, 1, 2, i32::MAX] {
            assert_eq!(
                preview_page(index, size),
                if size > 0 { index / size } else { 0 }
            );
        }
    }
}

#[test]
fn sparse_deltas_keep_duplicate_order_empty_intervening_rows_and_current_map() {
    let rows = previews(&[(40, "first"), (40, ""), (-1, "negative"), (40, "last")]);
    let PageUpdate {
        updates,
        preview_per_page,
    } = apply_page(2, &rows).unwrap();
    assert_eq!(preview_per_page, 20);
    assert_eq!(updates, vec![0, 2, 3]);
    let mut current = BTreeMap::from([(40, "newer".to_owned()), (99, "retained".into())]);
    for index in updates {
        current.insert(rows[index].position, rows[index].p_token.clone());
    }
    assert_eq!(
        current,
        BTreeMap::from([
            (-1, "negative".into()),
            (40, "last".into()),
            (99, "retained".into())
        ])
    );
}

#[test]
fn lookup_and_apply_cases_cover_signed_edges() {
    assert_eq!(preview_page(-7, 2), -3);
    assert_eq!(preview_page(i32::MAX, 0), 0);
    assert_eq!(
        apply(
            2,
            &[(40, "first"), (40, ""), (-1, "negative"), (40, "last")]
        ),
        Ok(update(20, vec![0, 2, 3]))
    );
    assert_eq!(
        apply(-1, &[(i32::MIN, "opaque")]),
        Ok(update(i32::MIN, vec![0]))
    );
    assert_eq!(apply(1, &[]), Err(InvalidInput));
}
