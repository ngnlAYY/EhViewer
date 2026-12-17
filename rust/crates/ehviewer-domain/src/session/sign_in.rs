//! The sign-in flow's decisions around the session lifecycle:
//! - the pages fetched after a sign-in, and which one probes `ExHentai`;
//! - the account name and gallery site the sign-in commits;
//! - when an avatar that fails to load refreshes the profile.
//!
//! Credentials and cookies never enter: the caller passes what its cookie store
//! found and runs the fetches. The sign-in form's checks belong to the sign-in
//! screen's state.

use super::GallerySite;

/// The avatar status that means the stored avatar URL is stale.
const AVATAR_MISSING_STATUS: i32 = 404;

/// A page fetched after a sign-in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FollowUpPage {
    /// The forums profile: the display name and avatar.
    Profile,
    /// `news.php`, which sets the `star` cookie the account flows read.
    News,
    /// `uconfig.php` on `site`, which sets that site's cookies.
    UserConfig,
}

/// One fetch that follows a sign-in. The caller runs every step at once and
/// waits for all of them; a failed step does not fail the sign-in.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FollowUpStep {
    /// What to fetch.
    pub page: FollowUpPage,
    /// The site of a `UserConfig` fetch.
    pub site: Option<GallerySite>,
    /// Whether to flush the cookie store after the request succeeds.
    pub flush_cookies: bool,
    /// Whether this step's success is `probe_succeeded`: its failure is an
    /// answer, so the caller does not log it.
    pub probe: bool,
}

/// What a completed sign-in commits.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Authentication {
    /// The account name to store.
    pub username: Option<String>,
    /// The gallery site to select.
    pub site: GallerySite,
}

fn step(
    page: FollowUpPage,
    site: Option<GallerySite>,
    flush_cookies: bool,
    probe: bool,
) -> FollowUpStep {
    FollowUpStep {
        page,
        site,
        flush_cookies,
        probe,
    }
}

/// The fetches to run once a sign-in has the identity cookies.
#[must_use]
pub fn follow_up_steps() -> Vec<FollowUpStep> {
    vec![
        step(FollowUpPage::Profile, None, false, false),
        step(FollowUpPage::News, None, false, false),
        // The public site's cookies, which the image limits read.
        step(
            FollowUpPage::UserConfig,
            Some(GallerySite::Public),
            true,
            false,
        ),
        // Succeeds only for accounts that can open ExHentai.
        step(
            FollowUpPage::UserConfig,
            Some(GallerySite::ExHentai),
            true,
            true,
        ),
    ]
}

/// What the sign-in commits: `username` is the name the password sign-in
/// response gave, `profile_name` the profile's display name when the profile
/// request succeeded, and `probe_succeeded` whether the probe step succeeded.
#[must_use]
pub fn authentication(
    username: Option<&str>,
    profile_name: Option<&str>,
    probe_succeeded: bool,
) -> Authentication {
    Authentication {
        // The profile's display name wins over the name the response gave.
        username: profile_name.or(username).map(str::to_owned),
        site: if probe_succeeded {
            GallerySite::ExHentai
        } else {
            GallerySite::Public
        },
    }
}

/// Whether a failed avatar load refreshes the profile: only a missing avatar
/// (HTTP 404) does.
#[must_use]
pub fn refresh_profile_after_avatar_failure(http_status: Option<i32>) -> bool {
    http_status == Some(AVATAR_MISSING_STATUS)
}

#[cfg(test)]
mod tests;
