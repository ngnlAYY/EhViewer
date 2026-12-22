//! The shell's configuration from the stored settings and the platform's
//! facts.

use ehviewer_data::settings::{TypedRead, WrongType};
use ehviewer_domain::settings::catalog;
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

impl From<WrongType> for Error {
    fn from(error: WrongType) -> Self {
        Self::Setting(error.0)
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
    let config = settings.with(|preferences| -> Result<_, Error> {
        Ok(Config {
            need_sign_in: preferences.try_flag(catalog::NEED_SIGN_IN)?,
            launch_page: preferences.try_number(catalog::LAUNCH_PAGE)?,
            has_network: facts.has_network,
            benchmark: facts.benchmark,
            authentication_supported,
            app_link_verify_tip_shown: preferences.try_flag(catalog::APP_LINK_VERIFY_TIP)?,
            metered_warning: preferences.try_flag(catalog::METERED_NETWORK_WARNING)?,
            platform: Platform {
                at_least_r: facts.sdk >= 30,
                at_least_q: facts.sdk >= 29,
                at_least_s: facts.sdk >= 31,
            },
        })
    });
    config.map_err(|_| Error::Setting("settings"))?
}

#[cfg(test)]
mod tests;
