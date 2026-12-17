//! The failure classification of a rejected response body.

use ehviewer_domain::session::{self, Action, Cause, Failure};
use ehviewer_http::Response;

use super::Engine;
use crate::error::Error;

/// Why a body is rejected.
#[derive(Debug)]
pub(crate) enum Rejection {
    /// A parser or a check reported this business failure.
    Failure(Failure),
    /// The body is not UTF-8 or a check rejected the parsed page, for the
    /// stated reason; no business failure applies.
    Unparsed(String),
    /// The operation fails with this error unless a higher-priority fact of
    /// the response applies.
    Rethrow(Error),
}

impl From<ehviewer_net::Error> for Rejection {
    fn from(error: ehviewer_net::Error) -> Self {
        Self::Failure(match error {
            ehviewer_net::Error::Failed(message) => Failure::Other(message),
            ehviewer_net::Error::NeedLogin => Failure::NeedLogin,
            ehviewer_net::Error::IpBanned(details) => Failure::IpBanned(details),
            ehviewer_net::Error::InsufficientFunds => Failure::InsufficientFunds,
        })
    }
}

impl From<ehviewer_net::gallery::Error> for Rejection {
    fn from(error: ehviewer_net::gallery::Error) -> Self {
        Self::Failure(failure_of(error))
    }
}

/// The business failure a gallery parser or planner reports.
pub(crate) fn failure_of(error: ehviewer_net::gallery::Error) -> Failure {
    use ehviewer_net::gallery::Error as Gallery;
    match error {
        Gallery::NoHits => Failure::NoHits,
        Gallery::NoWatched => Failure::NoWatched,
        Gallery::NoHathClient => Failure::NoHathClient,
        Gallery::InsufficientFunds => Failure::InsufficientFunds,
        Gallery::GalleryUnavailable(reason) => Failure::GalleryUnavailable(reason),
        Gallery::IpBanned(details) => Failure::IpBanned(details),
        Gallery::Invalid(message) => Failure::Other(message),
    }
}

impl Engine {
    /// The error of a rejected `response`, by the precedence of
    /// [`session::classify_failure`]. A parse failure is handed to the
    /// parse-error sink with the response body.
    pub(crate) fn classify(&self, response: &Response, rejection: Rejection) -> Error {
        let mut parse_cause = None;
        let (failure, cause, rethrown) = match rejection {
            Rejection::Failure(failure) => (Some(failure), Cause::Other, None),
            Rejection::Unparsed(message) => {
                parse_cause = Some(message);
                (
                    None,
                    Cause::Parse {
                        non_html_text: false,
                    },
                    None,
                )
            }
            Rejection::Rethrow(error) => (None, Cause::Other, Some(error)),
        };
        let facts = session::Response {
            host: response.url.host_str().unwrap_or_default().to_owned(),
            cf_mitigated: response.headers.get("cf-mitigated").map(str::to_owned),
            empty_body: response.body.is_empty(),
            failure,
            http_status: response.status,
            cause,
        };
        match session::classify_failure(&facts) {
            Action::CloudflareChallenge => Error::CloudflareChallenge,
            Action::EmptyBodyIpBanned { site } => Error::EmptyResponse(site),
            Action::Report(failure) => Error::Failure(failure),
            Action::HttpStatus => Error::HttpStatus(response.status),
            Action::ParseFailure => {
                self.record_parse_failure(&parse_cause.unwrap_or_default(), &response.body);
                Error::ParseFailure
            }
            // The engine never marks a parse cause as non-HTML text.
            Action::NonHtmlTextIpBanned => Error::ParseFailure,
            Action::Rethrow => rethrown.unwrap_or(Error::ParseFailure),
        }
    }
}

#[cfg(test)]
mod tests;
