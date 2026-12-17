use super::*;

#[test]
fn partitions_every_boolean_pattern_stably_including_repeated_selections() {
    for bits in 0_u32..256 {
        let listed: Vec<_> = (0..8).map(|i| bits & (1 << i) != 0).collect();
        let result = partition(&listed);
        let existing: Vec<_> = (0..8).filter(|&i| listed[i]).collect();
        let new: Vec<_> = (0..8).filter(|&i| !listed[i]).collect();
        assert_eq!(result.existing.len(), bits.count_ones() as usize);
        assert_eq!(result.existing, existing);
        assert_eq!(result.new, new);
    }
    assert_eq!(
        partition(&[]),
        Partition {
            existing: vec![],
            new: vec![]
        }
    );
    assert_eq!(partition(&[true; 1000]).existing.len(), 1000);
}

#[test]
fn default_start_follows_force_default_and_label_availability() {
    for bits in 0_u32..32 {
        let force = bits & 1 != 0;
        let has_default = bits & 2 != 0;
        let default_null = bits & 4 != 0;
        let default_exists = bits & 8 != 0;
        let has_labels = bits & 16 != 0;
        let default = if !has_default {
            DefaultLabel::Unset
        } else if default_null {
            DefaultLabel::Unlabeled
        } else {
            DefaultLabel::Label {
                exists: default_exists,
            }
        };
        let mut direct = force;
        let mut used = false;
        if !direct && has_default {
            direct = default_null || default_exists;
            used = direct;
        }
        if !direct && !has_labels {
            direct = true;
            used = false;
        }
        let expected = match (direct, used) {
            (false, _) => Start::Ask,
            (true, true) => Start::Default,
            (true, false) => Start::Unlabeled,
        };
        assert_eq!(default_start(force, default, has_labels), expected);
    }
}

#[test]
fn favorite_entry_asks_only_when_signed_in_without_a_default_slot() {
    let currents = [
        None,
        Some(Slot::Local),
        Some(Slot::Cloud(0)),
        Some(Slot::Cloud(9)),
    ];
    for missing in [false, true] {
        for current in currents {
            assert_eq!(
                favorite_entry(false, current, None, missing),
                FavoriteEntry::Decided(Some(Slot::Local))
            );
            assert_eq!(
                favorite_entry(false, current, Some(Slot::Cloud(3)), missing),
                FavoriteEntry::Decided(Some(Slot::Local))
            );
            assert_eq!(
                favorite_entry(true, current, None, missing),
                FavoriteEntry::Ask {
                    remove_row: current.is_some(),
                    fetch_note: matches!(current, Some(Slot::Cloud(_))) && missing,
                }
            );
            for default in [Slot::Local, Slot::Cloud(0), Slot::Cloud(9)] {
                assert_eq!(
                    favorite_entry(true, current, Some(default), missing),
                    FavoriteEntry::Decided(if current.is_some() {
                        None
                    } else {
                        Some(default)
                    })
                );
            }
        }
    }
}

#[test]
fn favorite_selection_maps_menu_rows_to_slots() {
    for (remove_row, rows) in [(false, 11_usize), (true, 12)] {
        for row in 0..rows {
            let expected = match row.checked_sub(usize::from(remove_row)) {
                None => None,
                Some(0) => Some(Slot::Local),
                Some(n) => Some(Slot::Cloud(u8::try_from(n - 1).unwrap())),
            };
            assert_eq!(favorite_selection(row, remove_row), Ok(expected));
        }
        assert_eq!(favorite_selection(rows, remove_row), Err(InvalidInput));
    }
}

#[test]
fn label_selection_maps_row_zero_to_the_default() {
    for row in 0..=3 {
        assert_eq!(label_selection(row, 3), Ok(row.checked_sub(1)));
    }
    assert_eq!(label_selection(0, 0), Ok(None));
    assert_eq!(label_selection(1, 0), Err(InvalidInput));
    assert_eq!(label_selection(4, 3), Err(InvalidInput));
}

#[test]
fn slot_ids_round_trip_and_reject_other_numbers() {
    for id in -1..=9 {
        assert_eq!(Slot::from_id(id).unwrap().id(), id);
    }
    for id in [i32::MIN, -3, -2, 10, i32::MAX] {
        assert_eq!(Slot::from_id(id), None);
    }
}
