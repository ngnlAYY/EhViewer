//! The session operations of the sign-in screens over the services.

use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::session::{SessionAttempt, SessionController};
use ehviewer_domain::settings::catalog;
use ehviewer_http::Credentials;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screen_rules::image_limits::{Funds, Limits};
use ehviewer_screens::env::{Account, Failure, Handoff, Usage, Work};

use super::failure::failure;

const DESKTOP_SITE: &str = catalog::DESKTOP_SITE.key;
const AVATAR: &str = catalog::AVATAR.key;

/// The session, the data services and the settings the screens use.
pub(super) struct Sessions {
    pub data: Arc<Data>,
    pub session: Arc<SessionController>,
    pub settings: SharedPreferences,
}

impl Account for Sessions {
    fn sign_in(&self, username: String, password: String) -> Work<Result<bool, Failure>> {
        let (data, session) = (Arc::clone(&self.data), Arc::clone(&self.session));
        Box::pin(async move {
            let attempt = session.begin_sign_in().await.map_err(failure)?;
            let identity = data
                .engine()
                .sign_in(&Credentials::new(username, password))
                .await
                .map_err(failure)?;
            session
                .post_login(&data, attempt, Some(&identity.username))
                .await
                .map_err(failure)
        })
    }

    fn enter_guest(&self) -> Work<Result<(), Failure>> {
        let session = Arc::clone(&self.session);
        Box::pin(async move { session.enter_guest().await.map_err(failure) })
    }

    fn begin_web_sign_in(&self) -> Work<Result<Box<dyn Handoff>, Failure>> {
        let (data, session) = (Arc::clone(&self.data), Arc::clone(&self.session));
        Box::pin(async move {
            let attempt = session.begin_sign_in().await.map_err(failure)?;
            Ok(Box::new(WebHandoff {
                data,
                session,
                attempt,
            }) as Box<dyn Handoff>)
        })
    }

    fn disable_desktop_site(&self) -> Result<(), Failure> {
        self.settings
            .change(|preferences| {
                preferences.set(DESKTOP_SITE.to_owned(), Value::Boolean(false));
            })
            .map(drop)
            .map_err(failure)
    }

    fn avatar(&self) -> Option<String> {
        super::settings_read::read_option(&self.settings, |preferences| {
            match preferences.get(AVATAR) {
                Some(Value::String(address)) => Some(address.clone()),
                _ => None,
            }
        })
    }

    fn image_limits(&self) -> Work<Result<Usage, Failure>> {
        let data = Arc::clone(&self.data);
        Box::pin(async move {
            let usage = data.engine().image_limits().await.map_err(failure)?;
            Ok(Usage {
                limits: Limits {
                    current: usage.limits.current,
                    maximum: usage.limits.maximum,
                    reset_cost: usage.limits.reset_cost,
                },
                funds: Funds {
                    gp: usage.funds.gp,
                    credit: usage.funds.credit,
                },
            })
        })
    }

    fn reset_image_limits(&self) -> Work<Result<(), Failure>> {
        let data = Arc::clone(&self.data);
        Box::pin(async move { data.engine().reset_image_limits().await.map_err(failure) })
    }
}

/// A sign-in the site's page is carrying out.
struct WebHandoff {
    data: Arc<Data>,
    session: Arc<SessionController>,
    attempt: SessionAttempt,
}

impl Handoff for WebHandoff {
    fn complete(self: Box<Self>) -> Work<Result<bool, Failure>> {
        Box::pin(async move {
            self.session
                .post_login(&self.data, self.attempt, None)
                .await
                .map_err(failure)
        })
    }
}

#[cfg(test)]
mod tests;
