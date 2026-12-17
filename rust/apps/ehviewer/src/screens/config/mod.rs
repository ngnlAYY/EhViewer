//! The shell's configuration from the stored settings and the platform's
//! facts.

use ehviewer_domain::settings::catalog::{self, Default, Setting};
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screen_rules::shell::{Config, Platform};

use super::Error;
use crate::services::Services;

/// What the platform reports for the shell at start.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Facts {
    /// The device has an active network.
    pub has_network: bool,
    /// The platform's API level.
    pub sdk: u32,
    /// A benchmark build.
    pub benchmark: bool,
}

fn boolean(preferences: &Preferences, setting: Setting) -> Result<bool, Error> {
    match (preferences.get(setting.key), setting.default) {
        (None, Default::Boolean(default)) => Ok(default),
        (Some(Value::Boolean(value)), _) => Ok(*value),
        _ => Err(Error::Setting(setting.key)),
    }
}

fn integer(preferences: &Preferences, setting: Setting) -> Result<i32, Error> {
    match (preferences.get(setting.key), setting.default) {
        (None, Default::Integer(default)) => Ok(default),
        (Some(Value::Integer(value)), _) => Ok(*value),
        _ => Err(Error::Setting(setting.key)),
    }
}

/// The shell's configuration over `services`' settings.
///
/// # Errors
///
/// [`Error::Setting`] when the settings cannot be read or a setting holds a
/// value of another type.
pub fn shell_config(services: &Services, facts: Facts) -> Result<Config, Error> {
    from_settings(
        &services.settings,
        services.effects.authentication_supported(),
        facts,
    )
}

pub(super) fn from_settings(
    settings: &SharedPreferences,
    authentication_supported: bool,
    facts: Facts,
) -> Result<Config, Error> {
    let Ok(preferences) = settings.read() else {
        return Err(Error::Setting("settings"));
    };
    Ok(Config {
        need_sign_in: boolean(&preferences, catalog::NEED_SIGN_IN)?,
        launch_page: integer(&preferences, catalog::LAUNCH_PAGE)?,
        has_network: facts.has_network,
        benchmark: facts.benchmark,
        authentication_supported,
        app_link_verify_tip_shown: boolean(&preferences, catalog::APP_LINK_VERIFY_TIP)?,
        metered_warning: boolean(&preferences, catalog::METERED_NETWORK_WARNING)?,
        platform: Platform {
            at_least_r: facts.sdk >= 30,
            at_least_q: facts.sdk >= 29,
            at_least_s: facts.sdk >= 31,
        },
    })
}

#[cfg(test)]
mod tests;
