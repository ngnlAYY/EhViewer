use ehviewer_screens::view::RowChanges;

use super::{Held, RowPatch};

fn read(
    changes: &RowChanges,
    held: u64,
    locale_changes: u64,
    total: usize,
) -> (RowPatch, Vec<usize>) {
    Held::new(held, locale_changes).patch(changes, total, |index| index)
}

#[test]
fn a_patch_sends_the_whole_list_then_only_what_changed() {
    let mut changes = RowChanges::default();
    changes.replaced(3);

    let (first, rows) = read(&changes, 0, 0, 3);
    assert_eq!((first.at, first.total, rows), (None, 3, vec![0, 1, 2]));

    let (same, rows) = read(&changes, first.revision, 0, 3);
    assert_eq!((same.at, rows), (Some(Vec::new()), Vec::new()));
    assert_eq!(same.revision, first.revision);

    changes.changed(1);
    let (one, rows) = read(&changes, first.revision, 0, 3);
    assert_eq!((one.at, rows), (Some(vec![1]), vec![1]));

    changes.grown(5);
    let (grown, rows) = read(&changes, one.revision, 0, 5);
    assert_eq!(
        (grown.at, grown.total, rows),
        (Some(vec![3, 4]), 5, vec![3, 4])
    );
}

#[test]
fn a_change_of_locale_sends_the_whole_list() {
    let mut changes = RowChanges::default();
    changes.replaced(2);
    let (before, _) = read(&changes, 0, 0, 2);

    let (after, rows) = read(&changes, before.revision, 1, 2);
    assert_eq!((after.at, rows), (None, vec![0, 1]));
    assert_ne!(after.revision, before.revision);

    let (next, rows) = read(&changes, after.revision, 1, 2);
    assert_eq!((next.at, rows), (Some(Vec::new()), Vec::new()));
}
