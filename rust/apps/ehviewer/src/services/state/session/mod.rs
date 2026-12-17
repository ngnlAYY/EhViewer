//! The session at startup and afterwards: the stored sign-in flags and the
//! profile, reconciled with the identity cookies the platform holds.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use ehviewer_data::Error;
use ehviewer_data::session::{Profile, SessionStore};
use ehviewer_domain::session::GallerySite;
use ehviewer_domain::session::lifecycle::{SessionLifecycleSnapshot, SessionMode};
use ehviewer_domain::settings::catalog;
use ehviewer_http::CookieJar;
use ehviewer_net::cookie::store::site_cookies;
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::shared::SharedPreferences;
use url::Url;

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

    /// Writes the cookies to persistent storage.
    fn flush(&self);
}

/// The session the settings file and the cookie store keep: the sign-in flags,
/// the account name and avatar, and the gallery site.
pub struct Store {
    settings: SharedPreferences,
    identity: Arc<dyn Identity>,
}

impl Store {
    /// The session kept in `settings` and `identity`.
    #[must_use]
    pub fn new(settings: SharedPreferences, identity: Arc<dyn Identity>) -> Self {
        Self { settings, identity }
    }
}

impl SessionStore for Store {
    fn snapshot(&self) -> Result<SessionLifecycleSnapshot, Error> {
        let preferences = self.settings.read()?;
        let has_auth_cookies = self.identity.has_signed_in();
        Ok(SessionLifecycleSnapshot {
            has_auth_cookies,
            stored_signed_in: boolean(&preferences, HAS_SIGNED_IN, has_auth_cookies)?,
            sign_in_required: boolean(&preferences, NEED_SIGN_IN, true)?,
            username: optional_text(&preferences, DISPLAY_NAME)?,
            site: if integer(&preferences, GALLERY_SITE, SITE_PUBLIC)? == SITE_EX {
                GallerySite::ExHentai
            } else {
                GallerySite::Public
            },
        })
    }

    fn clear_cookies(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        self.identity.remove_all_cookies()
    }

    fn flush_cookies(&self) {
        self.identity.flush();
    }

    fn set_profile(&self, profile: Option<&Profile>) -> Result<(), Error> {
        self.settings.change(|preferences| {
            let name = profile.map(|profile| profile.display_name.clone());
            let avatar = profile.and_then(|profile| profile.avatar.clone());
            put(preferences, DISPLAY_NAME, name);
            put(preferences, AVATAR, avatar);
        })?;
        Ok(())
    }

    fn publish(&self, mode: SessionMode, site: GallerySite) -> Result<(), Error> {
        self.settings.change(|preferences| {
            let site = match site {
                GallerySite::ExHentai => SITE_EX,
                GallerySite::Public => SITE_PUBLIC,
            };
            preferences.set(GALLERY_SITE.to_owned(), Value::Integer(site));
            preferences.set(
                HAS_SIGNED_IN.to_owned(),
                Value::Boolean(mode == SessionMode::Authenticated),
            );
            preferences.set(
                NEED_SIGN_IN.to_owned(),
                Value::Boolean(mode == SessionMode::SignInRequired),
            );
        })?;
        Ok(())
    }
}

/// Stores `text` under `key`, or removes the key.
fn put(preferences: &mut Preferences, key: &str, text: Option<String>) {
    if let Some(text) = text {
        preferences.set(key.to_owned(), Value::String(text));
    } else {
        preferences.remove(key);
    }
}

fn integer(preferences: &Preferences, key: &str, default: i32) -> Result<i32, Error> {
    match preferences.get(key) {
        None => Ok(default),
        Some(Value::Integer(value)) => Ok(*value),
        Some(_) => Err(Error::SettingType(key.to_owned())),
    }
}

fn boolean(preferences: &Preferences, key: &str, default: bool) -> Result<bool, Error> {
    match preferences.get(key) {
        None => Ok(default),
        Some(Value::Boolean(value)) => Ok(*value),
        Some(_) => Err(Error::SettingType(key.to_owned())),
    }
}

fn optional_text(preferences: &Preferences, key: &str) -> Result<Option<String>, Error> {
    match preferences.get(key) {
        None => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(Error::SettingType(key.to_owned())),
    }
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
