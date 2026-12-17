use super::{Action, Effect, update};

#[test]
fn clearing_asks_then_clears_and_says_so() {
    assert_eq!(update(Action::ClearTapped), vec![Effect::ConfirmClear]);
    assert_eq!(
        update(Action::ClearConfirmed),
        vec![Effect::ClearHistory, Effect::ShowCleared]
    );
}
