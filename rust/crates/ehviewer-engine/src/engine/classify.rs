//! The failure classification of a rejected response body.

use std::borrow::Cow;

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

impl From<Failure> for Rejection {
    fn from(failure: Failure) -> Self {
        Self::Failure(failure)
    }
}

impl From<ehviewer_net::Error> for Rejection {
    fn from(error: ehviewer_net::Error) -> Self {
        Self::Failure(failure_of(error))
    }
}

/// The business failure a parser or planner reports.
pub(crate) fn failure_of(error: ehviewer_net::Error) -> Failure {
    use ehviewer_net::Error as Net;
    match error {
        Net::NoHits => Failure::NoHits,
        Net::NoWatched => Failure::NoWatched,
        Net::NoHathClient => Failure::NoHathClient,
        Net::InsufficientFunds => Failure::InsufficientFunds,
        Net::NeedLogin => Failure::NeedLogin,
        Net::GalleryUnavailable(reason) => Failure::GalleryUnavailable(reason),
        Net::IpBanned(details) => Failure::IpBanned(details),
        Net::Invalid(message) => Failure::Other(message),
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
                (None, Cause::Parse, None)
            }
            Rejection::Rethrow(error) => (None, Cause::Other, Some(error)),
        };
        let facts = session::Response {
            host: response.url.host_str().unwrap_or_default().to_owned(),
            cf_mitigated: response.headers.get("cf-mitigated").map(Cow::into_owned),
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
            Action::Rethrow => rethrown.unwrap_or(Error::ParseFailure),
        }
    }
}

#[cfg(test)]
mod tests;
