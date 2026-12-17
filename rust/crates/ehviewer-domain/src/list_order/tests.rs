use super::*;

#[test]
fn finishing_a_drag_reindexes_the_interval_between_the_slots() {
    let p = finish_drag(4, 3, 1).unwrap();
    assert_eq!(p.indices, vec![1, 2, 3]);
    assert_eq!(p.positions, vec![1, 2, 3]);
}

#[test]
fn every_small_move_and_finish_matches_the_list_operations() {
    for count in 1..10 {
        for from in 0..count {
            for to in 0..count {
                for headers in [0, 2] {
                    let m = move_slots(count, from + headers, to + headers, headers).unwrap();
                    assert_eq!(m, Move { from, to });
                    let p = finish_drag(count, from, to).unwrap();
                    let expected: Vec<i32> = if from == to {
                        vec![]
                    } else {
                        (from.min(to)..=from.max(to)).collect()
                    };
                    assert_eq!(p.indices, expected);
                    assert_eq!(p.positions, expected);
                }
            }
        }
    }
    assert_eq!(
        finish_drag(0, -1, i32::MIN).unwrap().indices,
        Vec::<i32>::new()
    );
    assert_eq!(finish_drag(0, 55, 55).unwrap().indices, Vec::<i32>::new());
}

#[test]
fn suffix_preserves_sparse_duplicate_and_wrapped_positions() {
    let positions = vec![7, 7, i32::MIN, i32::MAX, -2];
    for removed in 0..5 {
        let p = delete_positions(&positions, removed).unwrap();
        let expected: Vec<_> = (removed + 1..5).collect();
        assert_eq!(p.indices, expected);
        assert_eq!(
            p.positions,
            positions
                .iter()
                .skip(usize::try_from(removed + 1).unwrap())
                .map(|p| p.wrapping_sub(1))
                .collect::<Vec<_>>()
        );
    }
    let p = delete_positions(&[9, 9, -1, i32::MIN], 1).unwrap();
    assert_eq!(p.indices, vec![2, 3]);
    assert_eq!(p.positions, vec![-2, i32::MAX]);
    assert_eq!(
        delete_positions(&[9, 9, -1, i32::MIN], 3).unwrap().indices,
        Vec::<i32>::new()
    );
    assert!(delete_positions(&[], 0).is_err());
    assert!(delete_positions(&[1], -1).is_err());
    assert!(delete_positions(&vec![0; MAX_ITEMS + 1], 0).is_err());
}

#[test]
fn rejects_bounds_and_overflow_without_partial_results() {
    for (count, from, to, headers) in [
        (-1, 0, 2, 0),
        (100_001, 0, 2, 0),
        (3, 0, 2, -1),
        (3, -1, 2, 0),
        (3, 0, 3, 0),
        (3, i32::MIN, 2, 2),
        (3, 2, i32::MIN, 2),
        (0, 0, 0, 0),
    ] {
        assert_eq!(
            move_slots(count, from, to, headers),
            Err(InvalidInput),
            "{count} {from} {to} {headers}"
        );
    }
    for (count, from, to) in [(-1, 0, 1), (3, 0, 3), (3, 3, 0), (100_001, 0, 1)] {
        assert_eq!(
            finish_drag(count, from, to),
            Err(InvalidInput),
            "{count} {from} {to}"
        );
    }
    let p = finish_drag(100_000, 0, 99_999).unwrap();
    assert_eq!(p.indices.len(), MAX_ITEMS);
}
