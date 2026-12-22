use super::{
    NeedLogin, SessionLifecycleCommand, SessionLifecyclePlan, SessionLifecycleSnapshot,
    SessionLifecycleState, SessionMode, SessionProfileUpdate, plan_session_lifecycle,
};
use crate::session::GallerySite;

#[test]
fn restore_normalizes_every_persisted_mode_and_cookie_combination() {
    let required = plan(
        &snapshot(true, true, true),
        SessionLifecycleCommand::Restore,
    )
    .expect("restore should plan");
    assert_eq!(
        required,
        non_authenticated(SessionMode::SignInRequired, true)
    );

    let authenticated = plan(
        &snapshot(true, true, false),
        SessionLifecycleCommand::Restore,
    )
    .expect("restore should plan");
    assert_eq!(authenticated.state.mode, SessionMode::Authenticated);
    assert_eq!(authenticated.state.username.as_deref(), Some("reader"));
    assert_eq!(authenticated.site, GallerySite::ExHentai);
    assert_eq!(authenticated.profile_update, SessionProfileUpdate::Keep);
    assert!(!authenticated.clear_cookies);

    let expired = plan(
        &snapshot(false, true, false),
        SessionLifecycleCommand::Restore,
    )
    .expect("restore should plan");
    assert_eq!(
        expired,
        non_authenticated(SessionMode::SignInRequired, false)
    );

    let stale_guest = plan(
        &snapshot(true, false, false),
        SessionLifecycleCommand::Restore,
    )
    .expect("restore should plan");
    assert_eq!(stale_guest, non_authenticated(SessionMode::Guest, true));

    let guest = plan(
        &snapshot(false, false, false),
        SessionLifecycleCommand::Restore,
    )
    .expect("restore should plan");
    assert_eq!(guest, non_authenticated(SessionMode::Guest, false));
}

#[test]
fn completed_sign_in_requires_cookies_and_updates_only_known_profile_data() {
    let known = plan(
        &snapshot(true, false, true),
        SessionLifecycleCommand::SignInSucceeded {
            username: Some("canonical".to_owned()),
            site: GallerySite::ExHentai,
        },
    )
    .expect("identity cookies should allow authentication");
    assert_eq!(known.state.mode, SessionMode::Authenticated);
    assert_eq!(known.state.username.as_deref(), Some("canonical"));
    assert_eq!(known.site, GallerySite::ExHentai);
    assert_eq!(
        known.profile_update,
        SessionProfileUpdate::Set {
            username: "canonical".to_owned(),
        }
    );

    let unknown = plan(
        &snapshot(true, false, true),
        SessionLifecycleCommand::SignInSucceeded {
            username: None,
            site: GallerySite::Public,
        },
    )
    .expect("WebView authentication may not know a username yet");
    assert_eq!(unknown.state.username.as_deref(), Some("reader"));
    assert_eq!(unknown.profile_update, SessionProfileUpdate::Keep);

    let error = plan(
        &snapshot(false, false, true),
        SessionLifecycleCommand::SignInSucceeded {
            username: Some("reader".to_owned()),
            site: GallerySite::Public,
        },
    )
    .expect_err("authentication without identity cookies must fail");
    assert_eq!(error, NeedLogin);
}

#[test]
fn guest_and_sign_out_clear_identity_with_distinct_navigation_modes() {
    let snapshot = snapshot(true, true, false);
    assert_eq!(
        plan(&snapshot, SessionLifecycleCommand::EnterGuest).expect("guest should plan"),
        non_authenticated(SessionMode::Guest, true)
    );
    assert_eq!(
        plan(&snapshot, SessionLifecycleCommand::SignOut).expect("sign-out should plan"),
        non_authenticated(SessionMode::SignInRequired, true)
    );
}

#[test]
fn restore_covers_all_eight_flag_combinations_and_anonymous_state() {
    for has_auth_cookies in [false, true] {
        for stored_signed_in in [false, true] {
            for sign_in_required in [false, true] {
                let restored = plan(
                    &snapshot(has_auth_cookies, stored_signed_in, sign_in_required),
                    SessionLifecycleCommand::Restore,
                )
                .expect("restore should plan");
                let expected = if sign_in_required {
                    non_authenticated(SessionMode::SignInRequired, has_auth_cookies)
                } else if stored_signed_in && has_auth_cookies {
                    SessionLifecyclePlan {
                        state: SessionLifecycleState {
                            mode: SessionMode::Authenticated,
                            username: Some("reader".to_owned()),
                        },
                        site: GallerySite::ExHentai,
                        clear_cookies: false,
                        profile_update: SessionProfileUpdate::Keep,
                    }
                } else if stored_signed_in {
                    non_authenticated(SessionMode::SignInRequired, false)
                } else {
                    non_authenticated(SessionMode::Guest, has_auth_cookies)
                };
                assert_eq!(restored, expected);
            }
        }
    }
    let anonymous = SessionLifecycleSnapshot {
        username: None,
        site: GallerySite::Public,
        ..snapshot(false, false, false)
    };
    assert_eq!(
        plan(&anonymous, SessionLifecycleCommand::Restore),
        Ok(non_authenticated(SessionMode::Guest, false))
    );
    assert_eq!(
        plan(&anonymous, SessionLifecycleCommand::SignOut),
        Ok(non_authenticated(SessionMode::SignInRequired, true))
    );
}

fn plan(
    snapshot: &SessionLifecycleSnapshot,
    command: SessionLifecycleCommand,
) -> Result<SessionLifecyclePlan, NeedLogin> {
    plan_session_lifecycle(snapshot, command)
}

fn snapshot(
    has_auth_cookies: bool,
    stored_signed_in: bool,
    sign_in_required: bool,
) -> SessionLifecycleSnapshot {
    SessionLifecycleSnapshot {
        has_auth_cookies,
        stored_signed_in,
        sign_in_required,
        username: Some("reader".to_owned()),
        site: GallerySite::ExHentai,
    }
}

fn non_authenticated(mode: SessionMode, clear_cookies: bool) -> SessionLifecyclePlan {
    SessionLifecyclePlan {
        state: SessionLifecycleState {
            mode,
            username: None,
        },
        site: GallerySite::Public,
        clear_cookies,
        profile_update: SessionProfileUpdate::Clear,
    }
}

#[test]
fn the_need_login_error_says_sign_in_is_required() {
    assert_eq!(NeedLogin.to_string(), "sign-in required");
}
