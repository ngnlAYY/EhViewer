use super::{Action, Effect, update};

use Effect::{ForgetNewUser, Leave, RejectEmpty, RejectWrong, ShowOverlay, TryPassword};

const fn opened(new_user: bool, on_start: bool) -> Action {
    Action::Opened { new_user, on_start }
}

#[test]
fn the_overlay_shows_for_a_new_user_or_on_every_start() {
    assert_eq!(update(opened(false, false)), vec![]);
    assert_eq!(
        update(opened(true, false)),
        vec![ShowOverlay, ForgetNewUser]
    );
    assert_eq!(update(opened(false, true)), vec![ShowOverlay]);
    assert_eq!(update(opened(true, true)), vec![ShowOverlay, ForgetNewUser]);
}

#[test]
fn a_blank_password_is_rejected_before_the_archive_tries_it() {
    assert_eq!(
        update(Action::PasswordEntered { blank: true }),
        vec![RejectEmpty]
    );
    assert_eq!(
        update(Action::PasswordEntered { blank: false }),
        vec![TryPassword]
    );
}

#[test]
fn a_tried_password_is_accepted_or_called_wrong() {
    assert_eq!(update(Action::PasswordTried { accepted: true }), vec![]);
    assert_eq!(
        update(Action::PasswordTried { accepted: false }),
        vec![RejectWrong]
    );
}

#[test]
fn a_dismissed_password_leaves_the_reader() {
    assert_eq!(update(Action::PasswordDismissed), vec![Leave]);
}
