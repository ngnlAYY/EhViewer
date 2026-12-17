use super::*;

fn sources() -> Vec<Category> {
    [Category::Local, Category::All]
        .into_iter()
        .chain((0..=9).map(Category::Cloud))
        .collect()
}

#[test]
fn deleting_uses_the_store_the_list_shows() {
    for source in sources() {
        let action = if source == Category::Local {
            Action::DeleteLocal
        } else {
            Action::DeleteCloud
        };
        assert_eq!(
            delete(source),
            Plan {
                action,
                refresh: true
            }
        );
    }
}

#[test]
fn moving_covers_the_cross_store_matrix() {
    for source in sources() {
        for destination in sources() {
            if destination == Category::All {
                assert_eq!(move_to(source, destination), Err(InvalidInput));
                continue;
            }
            let action = if source == destination {
                Action::None
            } else if source == Category::Local {
                Action::UploadThenRemoveLocal
            } else if destination == Category::Local {
                Action::SaveLocal
            } else {
                Action::MoveCloud
            };
            assert_eq!(
                move_to(source, destination),
                Ok(Plan {
                    action,
                    refresh: action != Action::None
                })
            );
        }
    }
}

#[test]
fn destination_rows_map_to_local_then_cloud_categories() {
    for rows in 1..=11 {
        for row in 0..rows {
            let expected = if row == 0 {
                Category::Local
            } else {
                Category::Cloud(u8::try_from(row - 1).unwrap())
            };
            assert_eq!(destination(row, rows), Ok(expected));
        }
        assert_eq!(destination(rows, rows), Err(InvalidInput));
    }
    assert_eq!(destination(0, 0), Err(InvalidInput));
    assert_eq!(destination(0, 12), Err(InvalidInput));
}

#[test]
fn only_unlisted_favourites_check_the_local_overlay() {
    assert!(needs_local_overlay(None));
    assert!(!needs_local_overlay(Some(Slot::Local)));
    assert!(!needs_local_overlay(Some(Slot::Cloud(4))));
}
