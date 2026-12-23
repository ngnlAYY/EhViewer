use std::sync::Arc;

use ehviewer_domain::settings::catalog;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;

use super::{Facts, from_settings, shell_config};
use crate::screens::Error;
use crate::services::testing::{closed_origin, routes};
use crate::services::{Desktop, Services};

const FACTS: Facts = Facts {
    has_network: true,
    sdk: 34,
    benchmark: false,
};

fn services(root: &std::path::Path) -> Arc<Services> {
    let services =
        Services::start(&Desktop::new(root).with_routes(routes(&closed_origin()))).unwrap();
    services.wait_for_background();
    Arc::new(services)
}

#[test]
fn the_settings_and_the_platform_make_the_configuration() {
    let root = tempfile::tempdir().unwrap();
    let services = services(root.path());
    let config = shell_config(&services, FACTS).unwrap();
    assert!(config.need_sign_in);
    assert_eq!(config.launch_page, 0);
    assert!(config.has_network && !config.benchmark);
    assert!(!config.authentication_supported);
    assert!(!config.app_link_verify_tip_shown && !config.metered_warning);
    assert!(config.platform.at_least_r && config.platform.at_least_q && config.platform.at_least_s);

    services
        .settings
        .change(|preferences| {
            preferences.set(catalog::NEED_SIGN_IN.key.to_owned(), Value::Boolean(false));
            preferences.set(catalog::LAUNCH_PAGE.key.to_owned(), Value::Integer(4));
            preferences.set(
                catalog::METERED_NETWORK_WARNING.key.to_owned(),
                Value::Boolean(true),
            );
            preferences.set(
                catalog::APP_LINK_VERIFY_TIP.key.to_owned(),
                Value::Boolean(true),
            );
        })
        .unwrap();
    let old = Facts {
        has_network: false,
        sdk: 29,
        benchmark: true,
    };
    let config = shell_config(&services, old).unwrap();
    assert!(!config.need_sign_in);
    assert_eq!(config.launch_page, 4);
    assert!(!config.has_network && config.benchmark);
    assert!(config.app_link_verify_tip_shown && config.metered_warning);
    assert!(
        !config.platform.at_least_r && config.platform.at_least_q && !config.platform.at_least_s
    );
}

#[test]
fn a_setting_of_another_type_is_refused_by_its_key() {
    let root = tempfile::tempdir().unwrap();
    let services = services(root.path());
    services
        .settings
        .change(|preferences| {
            preferences.set(catalog::LAUNCH_PAGE.key.to_owned(), Value::Boolean(true));
        })
        .unwrap();
    assert_eq!(
        shell_config(&services, FACTS),
        Err(Error::Setting(catalog::LAUNCH_PAGE.key))
    );
    services
        .settings
        .change(|preferences| {
            preferences.set(catalog::NEED_SIGN_IN.key.to_owned(), Value::Integer(1));
        })
        .unwrap();
    assert_eq!(
        shell_config(&services, FACTS),
        Err(Error::Setting(catalog::NEED_SIGN_IN.key))
    );
}

#[test]
fn an_unreadable_settings_file_returns_a_settings_error() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("broken.preferences_pb");
    std::fs::write(&path, [0xff_u8; 8]).unwrap();
    let broken = SharedPreferences::deferred(path);
    assert_eq!(
        from_settings(&broken, false, FACTS),
        Err(Error::Setting("settings"))
    );
}
