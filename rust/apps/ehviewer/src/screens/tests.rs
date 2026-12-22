use std::sync::Arc;

use ehviewer_domain::destination::Screen;
use ehviewer_screen_rules::shell::intent::Intent;
use ehviewer_screen_rules::shell::{self, Config, Platform};
use ehviewer_screens::env::Env;
use ehviewer_screens::navigator::Target;

use super::{Error, start_navigator};
use crate::services::testing::{closed_origin, routes};
use crate::services::{Desktop, Services};

fn config(launch_page: i32) -> Config {
    Config {
        need_sign_in: false,
        launch_page,
        has_network: true,
        benchmark: false,
        authentication_supported: false,
        app_link_verify_tip_shown: true,
        metered_warning: false,
        platform: Platform {
            at_least_r: true,
            at_least_q: true,
            at_least_s: true,
        },
    }
}

fn services(root: &std::path::Path) -> Arc<Services> {
    let services =
        Services::start(&Desktop::new(root).with_routes(routes(&closed_origin()))).unwrap();
    services.wait_for_background();
    Arc::new(services)
}

#[test]
fn the_services_are_the_environment_of_the_screens() {
    let root = tempfile::tempdir().unwrap();
    let services = services(root.path());
    let (ran, wait) = std::sync::mpsc::channel();
    Env::handle(services.as_ref()).spawn(async move { ran.send(()).unwrap() });
    wait.recv().unwrap();
    assert!(Arc::ptr_eq(
        &Env::effects(services.as_ref()),
        &services.effects
    ));
    assert!(Env::web_pages(services.as_ref()).is_none());
    assert_ne!(Env::libraries(services.as_ref()).libraries(), [] as [_; 0]);
    let filters = Env::filters(services.as_ref());
    let stored = Env::handle(services.as_ref()).block_on(filters.load());
    assert_eq!(stored.unwrap(), [] as [_; 0]);
}

#[test]
fn one_navigator_starts_over_the_services() {
    let root = tempfile::tempdir().unwrap();
    let services = services(root.path());
    let (mut navigator, setup) = start_navigator(&services, config(2), None, Intent::Main).unwrap();
    assert_ne!(setup, [] as [_; 0]);
    assert_eq!(navigator.shell().current(), Screen::Whatshot);
    navigator.navigate(Target::Settings, false);
    assert_eq!(navigator.view().stack.len(), 2);
    navigator.pump();

    let again = start_navigator(&services, config(2), None, Intent::Main);
    assert!(matches!(again, Err(Error::EventsTaken)));
}

#[test]
fn a_launch_page_outside_the_drawer_does_not_start() {
    let root = tempfile::tempdir().unwrap();
    let services = services(root.path());
    let started = start_navigator(&services, config(9), None, Intent::Main);
    assert!(matches!(
        started,
        Err(Error::Shell(shell::Error::LaunchPageOutOfRange(9)))
    ));
}

#[test]
fn a_copy_is_announced_in_the_applications_language_before_android_13() {
    use ehviewer_i18n::{Catalog, Locale, Str};
    use ehviewer_screens::env::Env;

    let root = tempfile::tempdir().unwrap();
    let mut services = Arc::into_inner(services(root.path())).expect("the only handle");
    for locale in [Locale::Base, Locale::Ja] {
        services.follow_locale(locale);
        services.sdk = 32;
        assert_eq!(
            services.copy_notice().as_deref(),
            Some(Catalog::new(locale).text(Str::CopiedToClipboard))
        );
        services.sdk = 33;
        assert_eq!(services.copy_notice(), None);
    }
}

#[test]
fn timeout_failure_maps_to_timeout_key_and_offload_catches_panics() {
    use ehviewer_i18n::{Catalog, Locale, Str};
    use ehviewer_screens::env::Failure;

    let mapped = super::failure::failure(ehviewer_http::Error::Timeout);
    let catalog = Catalog::new(Locale::resolve::<&str>(&[]));
    assert_eq!(mapped.text(catalog), catalog.text(Str::ErrorTimeout));

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let result: Result<(), Failure> = runtime.block_on(super::blocking::offload(|| panic!("boom")));
    assert!(result.is_err());
}
