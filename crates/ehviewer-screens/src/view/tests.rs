use super::Changes;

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
