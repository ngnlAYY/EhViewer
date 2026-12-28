use ehviewer_i18n::{Catalog, Locale, Str};
use ehviewer_screens::env::Failure;

use super::{PasswordIcon, SignInScreen, dialog_message};
use crate::ffi::Destination;
use crate::ffi::probe::Rig;
use crate::ffi::tests::{destinations, ready, until};

/// The screen of the gated start and the id of its entry.
fn gated(rig: &Rig) -> (std::sync::Arc<SignInScreen>, u64) {
    let snapshot = until(&rig.shell, &rig.notices, ready);
    assert_eq!(destinations(&snapshot), [Destination::SignIn]);
    let entry = snapshot.stack[0].id;
    (SignInScreen::open(&rig.shell, entry), entry)
}

#[test]
fn the_screen_shows_its_texts_in_the_shell_locale() {
    let rig = Rig::new(false, &[]);
    let (screen, _) = gated(&rig);
    let first = screen.snapshot().unwrap();
    assert_eq!(first.texts.sign_in, "Sign in");
    assert_eq!(first.texts.guest, "Guest mode");
    assert_eq!(first.texts.username_error, "Username cannot be empty");
    assert!(!first.show_username_error && !first.show_password_error);
    assert!(first.password_hidden && !first.progress_visible);
    assert_eq!(first.password_icon, PasswordIcon::Visibility);
    assert_eq!(first.dialog, None);

    rig.shell.set_locales(vec!["zh-CN".to_owned()]);
    let chinese = Catalog::new(Locale::resolve(&["zh-CN".to_owned()]));
    let localized = screen.snapshot().unwrap();
    assert_eq!(localized.texts.sign_in, chinese.text(Str::SignIn));
    assert_eq!(
        localized.texts.web_view,
        chinese.text(Str::SignInViaWebview)
    );
    assert_ne!(localized.texts, first.texts);
}

#[test]
fn the_fields_errors_stay_until_the_next_submit_and_replace_the_toggle() {
    let rig = Rig::new(false, &[]);
    let (screen, _) = gated(&rig);
    screen.toggle_password_visibility();
    let shown = screen.snapshot().unwrap();
    assert!(!shown.password_hidden);
    assert_eq!(shown.password_icon, PasswordIcon::VisibilityOff);
    screen.toggle_password_visibility();
    assert!(screen.snapshot().unwrap().password_hidden);

    screen.submit();
    let empty = screen.snapshot().unwrap();
    assert!(empty.show_username_error && !empty.show_password_error);
    assert_eq!(empty.focus_clears, 0);

    screen.set_username("name".to_owned());
    assert!(screen.snapshot().unwrap().show_username_error);
    screen.submit();
    let password = screen.snapshot().unwrap();
    assert!(!password.show_username_error && password.show_password_error);
    assert_eq!(password.password_icon, PasswordIcon::ErrorInfo);
    assert!(!password.progress_visible);
}

#[test]
fn a_failed_sign_in_shows_the_dialog_with_the_hint_until_it_is_dismissed() {
    let rig = Rig::new(false, &[]);
    let (screen, _) = gated(&rig);
    screen.set_username("name".to_owned());
    screen.set_password("secret".to_owned());
    screen.submit();
    rig.wait(|| screen.snapshot().unwrap().dialog.is_some());
    let failed = screen.snapshot().unwrap();
    let dialog = failed.dialog.unwrap();
    assert_eq!(dialog.title, "Sign in failed");
    assert_eq!(dialog.confirm, "Got it");
    let (message, hint) = dialog.message.split_once('\n').unwrap();
    assert_ne!(message, "");
    assert_eq!(
        hint,
        "If this issue continues, try \"Sign in via WebView\"."
    );
    assert!(!dialog.message.contains("secret"));
    assert!(!failed.progress_visible);
    assert!(failed.focus_clears > 0);

    screen.dismiss_failure();
    let after = screen.snapshot().unwrap();
    assert_eq!(after.dialog, None);
}

#[test]
fn a_refused_certificate_gets_no_web_view_hint() {
    let catalog = Catalog::new(Locale::Base);
    let message = |key| dialog_message(&Failure::keyed(key), catalog);
    assert_eq!(
        message(Str::ErrorCertificateRefused),
        "The server's certificate was refused"
    );
    assert_eq!(
        message(Str::ErrorTimeout),
        "Timeout\nIf this issue continues, try \"Sign in via WebView\"."
    );
}

#[test]
fn guest_mode_lifts_the_gate_and_the_handle_ends_with_its_entry() {
    let rig = Rig::new(false, &[]);
    let (screen, entry) = gated(&rig);
    screen.enter_guest();
    rig.wait(|| destinations(&rig.shell.snapshot()) == [Destination::HomePage]);
    assert_eq!(screen.snapshot(), None);
    screen.submit();
    assert_eq!(SignInScreen::open(&rig.shell, entry).snapshot(), None);
}

#[test]
fn the_links_leave_the_form_as_it_is_or_open_the_page_sign_in() {
    let rig = Rig::new(true, &[]);
    let (screen, entry) = gated(&rig);
    let before = screen.snapshot().unwrap();
    screen.open_registration();
    screen.dismiss_notice();
    assert_eq!(screen.snapshot().unwrap(), before);

    screen.open_web_view();
    let snapshot = until(&rig.shell, &rig.notices, |snapshot| {
        snapshot.stack.len() == 2
    });
    assert_eq!(
        destinations(&snapshot),
        [Destination::SignIn, Destination::WebViewSignIn]
    );
    assert_eq!(snapshot.stack[0].id, entry);
}
