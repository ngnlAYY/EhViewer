//! The sign-in flow's decisions around the session lifecycle ([ADR 0011]):
//! - the requests that follow a sign-in, and which one probes `ExHentai`;
//! - the account name and gallery site the sign-in commits;
//! - what a `WebView` sign-in page that stopped loading means;
//! - when an avatar that fails to load refreshes the profile.
//!
//! Credentials and cookies never enter: Android passes what its cookie store
//! found, and runs the requests. The sign-in form's checks belong to the
//! sign-in screen's state (C5).
//!
//! [ADR 0011]: ../../../../../../../docs/rewrite/adr/0011-rust-decides-http.md

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

use super::GallerySite;

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "signInFlow";
/// The largest request accepted, in CBOR bytes.
pub const MAX_REQUEST_BYTES: usize = 64 * 1024;
/// The avatar status that means the stored avatar URL is stale.
const AVATAR_MISSING_STATUS: i32 = 404;

/// The V1 operations.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SignInFlowKind {
    /// The requests to run once a sign-in has the identity cookies.
    FollowUp,
    /// What the sign-in commits: needs `username`, `profileName` and
    /// `probeSucceeded`.
    Authentication,
    /// A `WebView` sign-in page changed its loading state: needs `finished`,
    /// `completionInFlight`, `cloudflareBypassed` and `signedIn`.
    WebViewPage,
    /// The avatar failed to load: needs `httpStatus` when it was an HTTP
    /// failure.
    AvatarFailure,
}

/// A request that follows a sign-in.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FollowUpRequest {
    /// The forums profile: the display name and avatar.
    Profile,
    /// `news.php`, which sets the `star` cookie the account flows read.
    News,
    /// `uconfig.php` on `site`, which sets that site's cookies.
    UserConfig,
}

/// One request that follows a sign-in. Android runs every step at once and
/// waits for all of them; a failed step does not fail the sign-in.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowUpStep {
    /// What to request.
    pub request: FollowUpRequest,
    /// The site of a `userConfig` request.
    pub site: Option<GallerySite>,
    /// Whether to flush the cookie store after the request succeeds.
    pub flush_cookies: bool,
    /// Whether this step's success is `probeSucceeded`: its failure is an
    /// answer, so Android does not log it.
    pub probe: bool,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)]
pub struct SignInFlowRequest {
    /// Protocol version.
    pub version: u8,
    /// The operation.
    pub kind: SignInFlowKind,
    /// The name the password sign-in response gave.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    /// The profile's display name, when the profile request succeeded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_name: Option<String>,
    /// Whether the probe step succeeded.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub probe_succeeded: bool,
    /// Whether the page stopped loading.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub finished: bool,
    /// Whether a completion from an earlier page is still running.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub completion_in_flight: bool,
    /// Whether the cookie store holds a Cloudflare clearance.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cloudflare_bypassed: bool,
    /// Whether the cookie store holds the identity cookies.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signed_in: bool,
    /// The HTTP status of the failed avatar response.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_status: Option<i32>,
}

/// A V1 result; each kind fills its own fields.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)]
pub struct SignInFlowPlan {
    /// The operation, echoed.
    pub kind: SignInFlowKind,
    /// `followUp`: the requests to run.
    pub steps: Vec<FollowUpStep>,
    /// `authentication`: the account name to store.
    pub username: Option<String>,
    /// `authentication`: the gallery site to select.
    pub site: Option<GallerySite>,
    /// `webViewPage`: turn the "Desktop site" setting off.
    pub disable_desktop_site: bool,
    /// `webViewPage`: complete the sign-in.
    pub complete: bool,
    /// `avatarFailure`: refresh the profile.
    pub refresh_profile: bool,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &SignInFlowRequest) -> ApiEnvelope<SignInFlowPlan> {
    if request.version != API_VERSION {
        return ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error("Invalid sign-in flow request".to_owned()),
        );
    }
    ApiEnvelope::ok(API_VERSION, MODULE, plan(request))
}

fn step(
    request: FollowUpRequest,
    site: Option<GallerySite>,
    flush_cookies: bool,
    probe: bool,
) -> FollowUpStep {
    FollowUpStep {
        request,
        site,
        flush_cookies,
        probe,
    }
}

fn follow_up_steps() -> Vec<FollowUpStep> {
    vec![
        step(FollowUpRequest::Profile, None, false, false),
        step(FollowUpRequest::News, None, false, false),
        // The public site's cookies, which the image limits read.
        step(
            FollowUpRequest::UserConfig,
            Some(GallerySite::Public),
            true,
            false,
        ),
        // Succeeds only for accounts that can open ExHentai.
        step(
            FollowUpRequest::UserConfig,
            Some(GallerySite::ExHentai),
            true,
            true,
        ),
    ]
}

fn plan(request: &SignInFlowRequest) -> SignInFlowPlan {
    let mut plan = SignInFlowPlan {
        kind: request.kind,
        steps: Vec::new(),
        username: None,
        site: None,
        disable_desktop_site: false,
        complete: false,
        refresh_profile: false,
    };
    match request.kind {
        SignInFlowKind::FollowUp => plan.steps = follow_up_steps(),
        SignInFlowKind::Authentication => {
            // The profile's display name wins over the name the response gave.
            plan.username = request
                .profile_name
                .clone()
                .or_else(|| request.username.clone());
            plan.site = Some(if request.probe_succeeded {
                GallerySite::ExHentai
            } else {
                GallerySite::Public
            });
        }
        SignInFlowKind::WebViewPage => {
            if request.finished && !request.completion_in_flight {
                plan.disable_desktop_site = request.cloudflare_bypassed;
                plan.complete = request.signed_in;
            }
        }
        SignInFlowKind::AvatarFailure => {
            plan.refresh_profile = request.http_status == Some(AVATAR_MISSING_STATUS);
        }
    }
    plan
}

#[cfg(test)]
mod tests;
