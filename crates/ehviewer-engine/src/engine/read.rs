//! The page read: send, decide, parse, classify.

use ehviewer_http::{ApiKey, ApiRequest, Credentials, Response};
use ehviewer_net::exchange::Plan;

use super::Engine;
use super::classify::{Rejection, classify};
use crate::error::Error;

/// What a parser returns: the page, or why the body is rejected.
pub(crate) type Parsed<T> = Result<T, Rejection>;

impl Engine {
    /// Sends `plan` as a page to parse: the login bounce is an error, the
    /// body must be non-empty UTF-8, and `parse` turns it into the page.
    ///
    /// A rejection is classified with the response's facts.
    pub(crate) async fn page<T>(
        &self,
        plan: &Plan,
        credentials: Option<&Credentials>,
        parse: impl FnOnce(&str) -> Parsed<T>,
    ) -> Result<T, Error> {
        self.page_bytes(plan, credentials, text(parse)).await
    }

    /// Sends `plan` like [`Engine::page`], and hands the body bytes to
    /// `parse` as they are.
    pub(crate) async fn page_bytes<T>(
        &self,
        plan: &Plan,
        credentials: Option<&Credentials>,
        parse: impl FnOnce(&[u8]) -> Parsed<T>,
    ) -> Result<T, Error> {
        let response = self.transport().fetch(plan, credentials).await?;
        conclude(&response, parse)
    }

    /// Sends the JSON `request` as a page to parse, like [`Engine::page`].
    pub(crate) async fn api<T>(
        &self,
        request: &ApiRequest,
        key: Option<&ApiKey>,
        parse: impl FnOnce(&str) -> Parsed<T>,
    ) -> Result<T, Error> {
        let response = self.transport().fetch_api(request, key).await?;
        conclude(&response, text(parse))
    }
}

/// Runs `parse` on the body and classifies its rejection.
fn conclude<T>(response: &Response, parse: impl FnOnce(&[u8]) -> Parsed<T>) -> Result<T, Error> {
    parse(&response.body).map_err(|rejection| classify(response, rejection))
}

/// A body parser that wants non-empty UTF-8 text.
fn text<T>(parse: impl FnOnce(&str) -> Parsed<T>) -> impl FnOnce(&[u8]) -> Parsed<T> {
    move |body| match std::str::from_utf8(body) {
        Ok(text) if !text.is_empty() => parse(text),
        _ => Err(Rejection::Unparsed),
    }
}

#[cfg(test)]
mod tests;
