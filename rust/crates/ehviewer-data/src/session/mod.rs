//! The session of the account: sign-in, guest mode, sign-out and the profile.
//!
//! A [`SessionController`] serializes every change of the session around two
//! counters. A change that replaces the session (restore, a new sign-in, guest
//! mode, sign-out) advances the generation; remote work that runs outside the
//! lock (the follow-up requests of a sign-in, a profile read) commits only when
//! the generation it started under is still the current one, so a sign-out or
//! another sign-in makes stale work harmless. A change reads the stored state
//! through the [`SessionStore`], plans it with
//! `ehviewer_domain::session::lifecycle` and applies the plan in a task that
//! survives the cancellation of its caller, so the stored flags never disagree
//! with cookies that are already removed.
//!
//! - `controller`: the [`SessionController`] and its attempts.
//! - `post_login`: the requests that follow a sign-in, which
//!   `ehviewer_domain::session::sign_in` plans, and the profile refresh.
//! - `user_config`: the site's settings page, whose category names are stored.
//!
//! Credentials and cookies never enter this module: the sign-in's caller passes
//! the name the site reported, and the store reads the cookies.

mod controller;
mod post_login;
mod user_config;

use std::future::Future;
use std::pin::Pin;

use ehviewer_domain::contracts::AccountProfile;
use ehviewer_domain::session::GallerySite;
use ehviewer_domain::session::lifecycle::{SessionLifecycleSnapshot, SessionMode};

pub use controller::{SessionAttempt, SessionController};

use crate::error::Error;

/// The account presentation data: the name and the avatar address.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Profile {
    /// The display name shown in the account UI.
    pub display_name: String,
    /// The absolute avatar URL, or `None` when the account has no avatar.
    pub avatar: Option<String>,
}

impl From<AccountProfile> for Profile {
    fn from(profile: AccountProfile) -> Self {
        Self {
            display_name: profile.display_name,
            avatar: profile.avatar,
        }
    }
}

/// What the follow-up requests of a sign-in found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionAuthentication {
    /// The account name to store, which the profile's display name decided.
    pub username: Option<String>,
    /// The profile the follow-up read, when it did.
    pub profile: Option<Profile>,
    /// The gallery site the account can use.
    pub site: GallerySite,
}

/// The stored session and the platform's cookies, which the controller reads
/// and changes. Every method may be called from any thread.
pub trait SessionStore: Send + Sync {
    /// The stored flags, the account name and the site, with whether both
    /// identity cookies are present.
    ///
    /// # Errors
    /// [`Error::Preferences`] or [`Error::SettingType`] when the settings
    /// cannot be read.
    fn snapshot(&self) -> Result<SessionLifecycleSnapshot, Error>;

    /// Whether both identity cookies are present, without reading the stored
    /// settings.
    fn has_auth_cookies(&self) -> bool;

    /// Removes every cookie and resolves once the removal is complete.
    fn clear_cookies(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;

    /// Writes the cookies to persistent storage.
    fn flush_cookies(&self);

    /// Stores the account's display name and avatar; `None` removes both.
    ///
    /// # Errors
    /// [`Error::Preferences`] when the settings cannot be written.
    fn set_profile(&self, profile: Option<&Profile>) -> Result<(), Error>;

    /// Stores the session mode and the gallery site.
    ///
    /// # Errors
    /// [`Error::Preferences`] when the settings cannot be written.
    fn publish(&self, mode: SessionMode, site: GallerySite) -> Result<(), Error>;
}

#[cfg(test)]
mod tests;
