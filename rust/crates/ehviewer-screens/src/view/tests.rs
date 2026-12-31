use super::{Changes, RowChanges, Since};

#[tokio::test]
async fn a_bump_moves_the_revision_and_wakes_a_subscriber() {
    let changes = Changes::default();
    let mut receiver = changes.subscribe();
    let clone = changes.clone();
    assert_eq!(changes.revision(), 0);
    clone.bump();
    receiver.changed().await.unwrap();
    assert_eq!(*receiver.borrow_and_update(), 1);
    assert_eq!(changes.revision(), 1);
}

#[test]
fn a_child_counts_its_own_changes_and_moves_the_parent() {
    let parent = Changes::new();
    let first = parent.child();
    let second = parent.child();
    first.bump();
    first.clone().bump();
    second.bump();
    assert_eq!((first.revision(), second.revision()), (2, 1));
    assert_eq!(parent.revision(), 3);
    parent.bump();
    assert_eq!((first.revision(), second.revision()), (2, 1));
}

#[test]
fn a_reader_of_no_rows_reads_the_whole_list() {
    let rows = RowChanges::default();
    assert_eq!(rows.revision(), 1);
    assert_eq!(rows.since(0), Since::All);
    assert_eq!(rows.since(1), Since::Same);
    assert_eq!(rows.since(2), Since::All);
}

#[test]
fn marks_say_which_rows_to_read_again() {
    let mut rows = RowChanges::default();
    rows.replaced(3);
    assert_eq!(rows.since(1), Since::All);
    let held = rows.revision();
    assert_eq!(rows.since(held), Since::Same);
    rows.changed(1);
    rows.grown(5);
    assert_eq!(rows.since(held), Since::Rows(vec![1, 3, 4]));
    let held = rows.revision();
    rows.changed(0);
    assert_eq!(rows.since(held), Since::Rows(vec![0]));
    rows.changed_all();
    assert_eq!(rows.since(held), Since::All);
    let held = rows.revision();
    rows.grown(2);
    assert_eq!(rows.since(held), Since::All);
    let held = rows.revision();
    rows.changed(7);
    assert_eq!(rows.since(held), Since::All);
}

#[test]
fn a_touch_moves_the_revision_without_a_row() {
    let mut rows = RowChanges::default();
    rows.replaced(2);
    let held = rows.revision();
    rows.touched();
    assert!(rows.revision() > held);
    assert_eq!(rows.since(held), Since::Same);
}
