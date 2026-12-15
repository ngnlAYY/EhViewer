//! The session at startup: the stored sign-in flags reconciled with the
//! identity cookies the platform holds.

use ehviewer_domain::settings::catalog;
use std::future::Future;
use std::pin::Pin;

use ehviewer_domain::session::GallerySite;
use ehviewer_domain::session::lifecycle::{
    SessionLifecycleCommand, SessionLifecyclePlan, SessionLifecycleSnapshot, SessionMode,
    SessionProfileUpdate, plan_session_lifecycle,
};
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;

use ehviewer_http::CookieJar;
use ehviewer_net::cookie::store::site_cookies;
use url::Url;

use super::Error;
use super::stored::{boolean, integer, optional_text};

const HAS_SIGNED_IN: &str = catalog::HAS_SIGNED_IN.key;
const NEED_SIGN_IN: &str = catalog::NEED_SIGN_IN.key;
const DISPLAY_NAME: &str = catalog::DISPLAY_NAME.key;
const AVATAR: &str = catalog::AVATAR.key;
const GALLERY_SITE: &str = catalog::GALLERY_SITE.key;
const SITE_EX: i32 = 1;
const SITE_PUBLIC: i32 = 0;

/// The account the platform's cookie store holds.
pub trait Identity: Send + Sync {
    /// Whether both identity cookies are stored.
    fn has_signed_in(&self) -> bool;

    /// Removes every cookie and resolves once the removal is complete.
    fn remove_all_cookies(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

/// Reconciles the stored sign-in flags with the identity cookies: a sign-in
/// that is required stays required, a signed-in account without its cookies
/// must sign in again, and a guest keeps no cookies. The cookies are removed
/// before the flags, the display name and the avatar are written.
///
/// # Errors
/// [`Error::Settings`] when the settings file cannot be read or written;
/// [`Error::Setting`] when a stored flag holds a value of another type.
///
/// # Panics
/// Never: restoring needs no cookies, so the planner accepts the snapshot.
pub async fn restore(settings: &SharedPreferences, identity: &dyn Identity) -> Result<(), Error> {
    let preferences = settings.read()?;
    let has_auth_cookies = identity.has_signed_in();
    let snapshot = SessionLifecycleSnapshot {
        has_auth_cookies,
        stored_signed_in: boolean(&preferences, HAS_SIGNED_IN, has_auth_cookies)?,
        sign_in_required: boolean(&preferences, NEED_SIGN_IN, true)?,
        username: optional_text(&preferences, DISPLAY_NAME)?,
        site: if integer(&preferences, GALLERY_SITE, SITE_PUBLIC)? == SITE_EX {
            GallerySite::ExHentai
        } else {
            GallerySite::Public
        },
    };
    let plan = plan_session_lifecycle(&snapshot, SessionLifecycleCommand::Restore)
        .expect("restoring needs no cookies");
    commit(settings, identity, &plan).await
}

async fn commit(
    settings: &SharedPreferences,
    identity: &dyn Identity,
    plan: &SessionLifecyclePlan,
) -> Result<(), Error> {
    if plan.clear_cookies {
        identity.remove_all_cookies().await;
    }
    settings.change(|preferences| {
        if plan.profile_update == SessionProfileUpdate::Clear {
            preferences.remove(DISPLAY_NAME);
            preferences.remove(AVATAR);
        }
        let site = match plan.site {
            GallerySite::ExHentai => SITE_EX,
            GallerySite::Public => SITE_PUBLIC,
        };
        preferences.set(GALLERY_SITE.to_owned(), Value::Integer(site));
        preferences.set(
            HAS_SIGNED_IN.to_owned(),
            Value::Boolean(plan.state.mode == SessionMode::Authenticated),
        );
        preferences.set(
            NEED_SIGN_IN.to_owned(),
            Value::Boolean(plan.state.mode == SessionMode::SignInRequired),
        );
    })?;
    Ok(())
}

/// Whether the account can read page tokens from the multi-page viewer, by the
/// Hath perks the cookie jar holds.
///
/// # Panics
/// Never: the site URL is a constant.
pub fn mpv_available(jar: &dyn CookieJar) -> bool {
    let site = Url::parse("https://e-hentai.org").expect("a valid constant URL");
    site_cookies(jar.stored(&site).as_deref()).mpv_available()
}

#[cfg(test)]
mod tests;
