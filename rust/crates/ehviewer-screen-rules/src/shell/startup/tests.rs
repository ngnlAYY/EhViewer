use crate::shell::snackbar::{Message, Snackbar, SnackbarResult};
use crate::shell::tests::{CONFIG, PLATFORM, composed, navigate, run};
use crate::shell::{Action, Config, Effect, Platform};
use ehviewer_domain::destination::Destination;

const WITH_TIP_PENDING: Config = Config {
    app_link_verify_tip_shown: false,
    ..CONFIG
};

fn failed(text: &str) -> Effect<String> {
    Effect::ShowSnackbar(Snackbar::plain(Message::UpdateFailed(text.to_owned())))
}

#[test]
fn a_valid_download_location_goes_on_to_the_update_check() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(&mut state, Action::DownloadLocationChecked { valid: true }),
        vec![Effect::CheckForUpdate]
    );
    assert_eq!(
        run(&mut state, Action::DownloadLocationChecked { valid: true }),
        [] as [_; 0]
    );
}

#[test]
fn an_invalid_download_location_warns_and_opens_the_download_settings_when_confirmed() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(&mut state, Action::DownloadLocationChecked { valid: false }),
        vec![Effect::ShowDownloadLocationDialog]
    );
    assert_eq!(
        run(&mut state, Action::DialogConfirmed),
        vec![
            navigate(Destination::DownloadSettings),
            Effect::CheckForUpdate
        ]
    );
}

#[test]
fn dismissing_the_download_location_warning_goes_on_without_navigating() {
    let mut state = composed(CONFIG);
    run(&mut state, Action::DownloadLocationChecked { valid: false });
    assert_eq!(
        run(&mut state, Action::DialogDismissed),
        vec![Effect::CheckForUpdate]
    );
}

#[test]
fn without_a_network_the_checks_end_with_the_no_network_snackbar() {
    let mut state = composed(Config {
        has_network: false,
        ..CONFIG
    });
    assert_eq!(
        run(&mut state, Action::DownloadLocationChecked { valid: true }),
        vec![Effect::ShowSnackbar(Snackbar::plain(Message::NoNetwork))]
    );
}

#[test]
fn the_app_links_are_read_only_from_api_31_while_the_tip_is_pending() {
    let mut state = composed(WITH_TIP_PENDING);
    assert_eq!(
        run(&mut state, Action::DownloadLocationChecked { valid: true }),
        vec![Effect::ReadAppLinks]
    );
    let old = Config {
        platform: Platform {
            at_least_s: false,
            ..PLATFORM
        },
        ..WITH_TIP_PENDING
    };
    let mut state = composed(old);
    assert_eq!(
        run(&mut state, Action::DownloadLocationChecked { valid: true }),
        vec![Effect::CheckForUpdate]
    );
}

fn at_app_links() -> crate::shell::State {
    let mut state = composed(WITH_TIP_PENDING);
    run(&mut state, Action::DownloadLocationChecked { valid: true });
    state
}

#[test]
fn verified_or_unreported_app_links_go_on_to_the_update_check() {
    for read in [None, Some(false)] {
        let mut state = at_app_links();
        assert_eq!(
            run(&mut state, Action::AppLinksRead(read)),
            vec![Effect::CheckForUpdate]
        );
        assert_eq!(
            run(&mut state, Action::AppLinksRead(Some(true))),
            [] as [_; 0]
        );
    }
}

#[test]
fn confirming_the_app_link_prompt_opens_the_settings_and_stores_a_checked_box() {
    let mut state = at_app_links();
    assert_eq!(
        run(&mut state, Action::AppLinksRead(Some(true))),
        vec![Effect::ShowAppLinkDialog]
    );
    run(&mut state, Action::AppLinkBoxChecked(true));
    assert_eq!(
        run(&mut state, Action::DialogConfirmed),
        vec![Effect::StoreAppLinkVerifyTip, Effect::OpenAppLinkSettings]
    );
    assert_eq!(
        run(
            &mut state,
            Action::AppLinkSettingsOpened { succeeded: true }
        ),
        vec![Effect::CheckForUpdate]
    );
}

#[test]
fn a_failed_app_link_settings_launch_opens_the_application_details() {
    let mut state = at_app_links();
    run(&mut state, Action::AppLinksRead(Some(true)));
    assert_eq!(
        run(&mut state, Action::DialogConfirmed),
        vec![Effect::OpenAppLinkSettings]
    );
    assert_eq!(
        run(
            &mut state,
            Action::AppLinkSettingsOpened { succeeded: false }
        ),
        vec![Effect::OpenApplicationDetails, Effect::CheckForUpdate]
    );
    assert_eq!(
        run(
            &mut state,
            Action::AppLinkSettingsOpened { succeeded: false }
        ),
        [] as [_; 0]
    );
}

#[test]
fn cancelling_the_app_link_prompt_stores_a_checked_box_and_dismissing_it_stores_nothing() {
    let mut state = at_app_links();
    run(&mut state, Action::AppLinksRead(Some(true)));
    run(&mut state, Action::AppLinkBoxChecked(true));
    assert_eq!(
        run(&mut state, Action::DialogCancelPressed),
        vec![Effect::StoreAppLinkVerifyTip, Effect::CheckForUpdate]
    );

    let mut state = at_app_links();
    run(&mut state, Action::AppLinksRead(Some(true)));
    assert_eq!(
        run(&mut state, Action::DialogCancelPressed),
        vec![Effect::CheckForUpdate]
    );

    let mut state = at_app_links();
    run(&mut state, Action::AppLinksRead(Some(true)));
    run(&mut state, Action::AppLinkBoxChecked(true));
    assert_eq!(
        run(&mut state, Action::DialogDismissed),
        vec![Effect::CheckForUpdate]
    );
}

#[test]
fn dialog_buttons_do_nothing_without_a_matching_dialog() {
    let mut state = composed(CONFIG);
    assert_eq!(run(&mut state, Action::DialogConfirmed), [] as [_; 0]);
    assert_eq!(run(&mut state, Action::DialogCancelPressed), [] as [_; 0]);
    assert_eq!(run(&mut state, Action::DialogDismissed), [] as [_; 0]);
    assert_eq!(
        run(&mut state, Action::AppLinkBoxChecked(true)),
        [] as [_; 0]
    );
}

fn at_update() -> crate::shell::State {
    let mut state = composed(CONFIG);
    run(&mut state, Action::DownloadLocationChecked { valid: true });
    state
}

#[test]
fn no_newer_release_ends_the_checks_quietly() {
    let mut state = at_update();
    assert_eq!(
        run(&mut state, Action::UpdateChecked(Ok(false))),
        [] as [_; 0]
    );
    assert_eq!(
        run(&mut state, Action::UpdateChecked(Ok(true))),
        [] as [_; 0]
    );
}

#[test]
fn a_failed_update_check_shows_its_text_in_a_snackbar() {
    let mut state = at_update();
    assert_eq!(
        run(&mut state, Action::UpdateChecked(Err("offline".to_owned()))),
        vec![failed("offline")]
    );
}

#[test]
fn a_newer_release_is_offered_and_the_offer_may_fail() {
    let mut state = at_update();
    assert_eq!(
        run(&mut state, Action::UpdateChecked(Ok(true))),
        vec![Effect::OfferNewVersion]
    );
    assert_eq!(
        run(&mut state, Action::NewVersionOffered(Ok(()))),
        [] as [_; 0]
    );
    assert_eq!(
        run(&mut state, Action::NewVersionOffered(Ok(()))),
        [] as [_; 0]
    );

    let mut state = at_update();
    run(&mut state, Action::UpdateChecked(Ok(true)));
    assert_eq!(
        run(&mut state, Action::NewVersionOffered(Err("bad".to_owned()))),
        vec![failed("bad")]
    );
}

#[test]
fn a_new_dialog_replaces_the_one_on_screen_and_ends_its_flow() {
    let mut state = composed(CONFIG);
    run(&mut state, Action::DownloadLocationChecked { valid: false });
    let effects = run(
        &mut state,
        Action::NewIntent(crate::shell::intent::Intent::View(Some(
            crate::shell::intent::Uri::Other {
                text: "https://nowhere".to_owned(),
            },
        ))),
    );
    assert_eq!(
        effects,
        vec![
            Effect::CheckForUpdate,
            Effect::PromptUrlText {
                initial: "https://nowhere".to_owned()
            }
        ]
    );
}

#[test]
fn replacing_the_update_offer_ends_the_checks() {
    let mut state = at_update();
    run(&mut state, Action::UpdateChecked(Ok(true)));
    let effects = run(
        &mut state,
        Action::NewIntent(crate::shell::intent::Intent::View(Some(
            crate::shell::intent::Uri::Other {
                text: "https://nowhere".to_owned(),
            },
        ))),
    );
    assert_eq!(
        effects,
        vec![Effect::PromptUrlText {
            initial: "https://nowhere".to_owned()
        }]
    );
    assert_eq!(
        run(&mut state, Action::NewVersionOffered(Ok(()))),
        [] as [_; 0]
    );
    let result = run(
        &mut state,
        Action::SnackbarFinished(SnackbarResult::Dismissed),
    );
    assert_eq!(result, [] as [_; 0]);
}

#[test]
fn replacing_the_app_link_prompt_goes_on_to_the_update_check() {
    let mut state = at_app_links();
    run(&mut state, Action::AppLinksRead(Some(true)));
    let effects = run(
        &mut state,
        Action::NewIntent(crate::shell::intent::Intent::View(Some(
            crate::shell::intent::Uri::Other {
                text: "https://nowhere".to_owned(),
            },
        ))),
    );
    assert_eq!(effects[0], Effect::CheckForUpdate);
}
