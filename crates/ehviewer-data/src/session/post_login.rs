//! The requests that follow a sign-in, and the profile refresh.

use ehviewer_domain::session::GallerySite as SessionSite;
use ehviewer_domain::session::sign_in::{
    FollowUpPage, FollowUpStep, authentication, follow_up_steps,
    refresh_profile_after_avatar_failure,
};
use ehviewer_net::gallery::GallerySite;
use futures_util::future::join_all;

use super::{Profile, SessionAttempt, SessionAuthentication, SessionController, SessionStore};
use crate::data::Data;
use crate::error::Error;

impl SessionController {
    /// Completes the sign-in of `attempt` after the site accepted the
    /// credentials: runs the follow-up requests at once, then commits what they
    /// found. `username` is the name the site reported, when it did. Returns
    /// whether the attempt committed; see [`Self::finish_sign_in`].
    ///
    /// A failed follow-up request does not fail the sign-in; it is logged,
    /// unless it is the `ExHentai` probe, whose failure is an answer.
    ///
    /// # Errors
    /// As [`Self::finish_sign_in`].
    pub async fn post_login(
        &self,
        data: &Data,
        attempt: SessionAttempt,
        username: Option<&str>,
    ) -> Result<bool, Error> {
        self.finish_sign_in(attempt, follow_up(data, &**self.store(), username))
            .await
    }

    /// Reads the profile again and stores it unless a newer session change
    /// superseded the read. A failed read is logged. Returns whether the
    /// profile was stored.
    pub async fn refresh_account(&self, data: &Data) -> bool {
        let refreshed = self
            .refresh_profile(|| async { Ok(Profile::from(data.engine().profile().await?)) })
            .await;
        refreshed.unwrap_or_else(|_| {
            log::warn!("Account profile refresh failed");
            false
        })
    }

    /// Refreshes the profile when an avatar that failed to load answered with
    /// `http_status` 404: the avatar address is out of date. Returns whether
    /// the profile was stored.
    pub async fn avatar_failed(&self, data: &Data, http_status: Option<i32>) -> bool {
        refresh_profile_after_avatar_failure(http_status) && self.refresh_account(data).await
    }
}

/// Runs every follow-up step at once and decides what they found.
async fn follow_up(
    data: &Data,
    store: &dyn SessionStore,
    username: Option<&str>,
) -> SessionAuthentication {
    let steps = follow_up_steps();
    let results = join_all(steps.iter().map(|step| attempt(data, store, step))).await;
    let profile = results.iter().flatten().flatten().next().cloned();
    let probe_succeeded = steps
        .iter()
        .zip(&results)
        .any(|(step, result)| step.probe && result.is_some());
    let decided = authentication(
        username,
        profile
            .as_ref()
            .map(|profile| profile.display_name.as_str()),
        probe_succeeded,
    );
    SessionAuthentication {
        username: decided.username,
        profile,
        site: decided.site,
    }
}

/// Runs `step`: `None` when it failed, else the profile a profile step read.
async fn attempt(
    data: &Data,
    store: &dyn SessionStore,
    step: &FollowUpStep,
) -> Option<Option<Profile>> {
    let Ok(profile) = run(data, store, step).await else {
        if !step.probe {
            log::warn!("Session follow-up {:?} failed", step.page);
        }
        return None;
    };
    Some(profile)
}

async fn run(
    data: &Data,
    store: &dyn SessionStore,
    step: &FollowUpStep,
) -> Result<Option<Profile>, Error> {
    let profile = match step.page {
        FollowUpPage::Profile => Some(Profile::from(data.engine().profile().await?)),
        FollowUpPage::News => {
            data.engine().news(false).await?;
            None
        }
        FollowUpPage::UserConfig => {
            let site = match step.site {
                Some(SessionSite::ExHentai) => GallerySite::ExHentai,
                Some(SessionSite::Public) | None => GallerySite::Public,
            };
            data.user_config(site).await?;
            None
        }
    };
    if step.flush_cookies {
        store.flush_cookies();
    }
    Ok(profile)
}
