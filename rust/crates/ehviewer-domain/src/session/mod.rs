//! Session decisions: lifecycle transitions, sign-in follow-up and the
//! classification of failed responses.
//!
//! The caller owns HTTP clients, cookies, credentials, response bodies,
//! localized messages, parse-error files and exception types. [`lifecycle`]
//! plans startup, authentication and logout state, [`sign_in`] plans what
//! follows a sign-in, and [`classify_failure`] applies the failed-response
//! precedence and returns one action.

pub mod lifecycle;
pub mod sign_in;

use std::fmt;

/// The public gallery host.
const PUBLIC_HOST: &str = "e-hentai.org";
/// The restricted gallery host, whose empty responses get the Sad Panda message.
const EXHENTAI_HOST: &str = "exhentai.org";
/// The `cf-mitigated` value Cloudflare sends with a challenge page.
const CLOUDFLARE_CHALLENGE: &str = "challenge";

/// A gallery site. In the empty-response message policy, `Public` covers every
/// public, API or forums host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GallerySite {
    /// The public e-hentai site, which uses the localized IP-ban message.
    Public,
    /// The restricted `ExHentai` site, which uses the Sad Panda message.
    ExHentai,
}

impl GallerySite {
    /// The site of a stored setting value: 1 is `ExHentai`, anything else the
    /// public site.
    #[must_use]
    pub const fn from_setting(value: i32) -> Self {
        if value == 1 {
            Self::ExHentai
        } else {
            Self::Public
        }
    }

    /// The value the setting stores for the site.
    #[must_use]
    pub const fn setting_value(self) -> i32 {
        match self {
            Self::Public => 0,
            Self::ExHentai => 1,
        }
    }

    /// The site's host name.
    #[must_use]
    pub const fn host(self) -> &'static str {
        match self {
            Self::Public => PUBLIC_HOST,
            Self::ExHentai => EXHENTAI_HOST,
        }
    }

    /// The site's origin: its host over HTTPS.
    #[must_use]
    pub const fn origin(self) -> &'static str {
        match self {
            Self::Public => "https://e-hentai.org",
            Self::ExHentai => "https://exhentai.org",
        }
    }

    /// The site's own configuration page.
    #[must_use]
    pub fn user_config_url(self) -> String {
        format!("https://{}/uconfig.php", self.host())
    }

    /// The page of the account's tag subscriptions.
    #[must_use]
    pub fn my_tags_url(self) -> String {
        format!("https://{}/mytags", self.host())
    }
}

/// A business failure the remote service reports in a response.
///
/// Transport failures are not business failures; the network layer reports
/// them separately.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// A catalog or search query completed but matched no galleries.
    NoHits,
    /// The watched-only catalog contains no matching galleries.
    NoWatched,
    /// The session is absent, expired or otherwise requires sign-in.
    NeedLogin,
    /// The operation requires a configured H@H client.
    NoHathClient,
    /// The account lacks the funds the operation needs.
    InsufficientFunds,
    /// The gallery cannot be opened; the value is the reason the server gave.
    GalleryUnavailable(String),
    /// Requests from the current IP address are blocked; the value gives details.
    IpBanned(String),
    /// Any other failure; the value is a diagnostic message.
    Other(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoHits => f.write_str("no matching galleries"),
            Self::NoWatched => f.write_str("no matching watched galleries"),
            Self::NeedLogin => f.write_str("sign-in required"),
            Self::NoHathClient => f.write_str("no H@H client configured"),
            Self::InsufficientFunds => f.write_str("insufficient funds"),
            Self::GalleryUnavailable(reason) => write!(f, "gallery unavailable: {reason}"),
            Self::IpBanned(details) => write!(f, "IP address banned: {details}"),
            Self::Other(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for Failure {}

/// The category of the underlying parse or transport failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// A parser rejected the response body.
    Parse,
    /// Any other failure, preserved when no higher-priority fact applies.
    Other,
}

/// Facts about one failed response; no URL path, query, header besides
/// `cf-mitigated`, or body is included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// The request URL's host.
    pub host: String,
    /// The response's `cf-mitigated` header, when it has one.
    pub cf_mitigated: Option<String>,
    /// Whether the buffered response body is empty.
    pub empty_body: bool,
    /// The business failure decoded from the response, if any.
    pub failure: Option<Failure>,
    /// The HTTP status code.
    pub http_status: u16,
    /// The category of the original failure.
    pub cause: Cause,
}

/// What to do about a failed response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Start the Cloudflare challenge flow.
    CloudflareChallenge,
    /// Report the empty-response IP ban for the host category.
    EmptyBodyIpBanned {
        /// Host category selecting the localized or Sad Panda message.
        site: GallerySite,
    },
    /// Report this business failure.
    Report(Failure),
    /// Apply the HTTP status check and its exception text.
    HttpStatus,
    /// Persist the parse error and report the localized parse failure.
    ParseFailure,
    /// Report the original failure unchanged.
    Rethrow,
}

/// Classifies one failed response without receiving secrets or response bytes.
///
/// Precedence: Cloudflare, empty response, gallery-unavailable failure, HTTP
/// status, remaining business failures, parser-specific handling, then the
/// original failure.
#[must_use]
pub fn classify_failure(response: &Response) -> Action {
    if response.cf_mitigated.as_deref() == Some(CLOUDFLARE_CHALLENGE) {
        Action::CloudflareChallenge
    } else if response.empty_body {
        Action::EmptyBodyIpBanned {
            site: if response.host == EXHENTAI_HOST {
                GallerySite::ExHentai
            } else {
                GallerySite::Public
            },
        }
    } else if let Some(failure @ Failure::GalleryUnavailable(_)) = response.failure.as_ref() {
        Action::Report(failure.clone())
    } else if !(200..=299).contains(&response.http_status) {
        Action::HttpStatus
    } else if let Some(failure) = response.failure.clone() {
        Action::Report(failure)
    } else {
        match response.cause {
            Cause::Parse => Action::ParseFailure,
            Cause::Other => Action::Rethrow,
        }
    }
}

#[cfg(test)]
mod tests;
