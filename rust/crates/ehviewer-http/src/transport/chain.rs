//! One exchange: the requests of a plan and its redirects.

use std::time::Duration;

use ehviewer_net::exchange::{Method, Plan};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, COOKIE, HeaderValue, LOCATION, SET_COOKIE};
use url::Url;

use super::Transport;
use super::location::{MAX_REDIRECTS, is_redirect, parse_url, redirect_target};
use super::request::{FORM_CONTENT_TYPE, JSON_CONTENT_TYPE, Prepared, header_value, prepare};
use crate::credentials::Credentials;
use crate::error::Error;

/// The last response of an exchange and the URL it answers, which is the URL
/// the plan or a redirect named, whatever route carried the request.
pub(super) struct Exchanged {
    pub(super) response: reqwest::Response,
    pub(super) url: Url,
}

impl Transport {
    /// Sends the plan and follows its redirects; returns the last response,
    /// whose body is unread.
    ///
    /// Each request carries the stored cookies of its URL, and each response's
    /// `Set-Cookie` headers are stored before its redirect is followed. A
    /// `json` body replaces the plan's form. `per_request` bounds each
    /// request, body included.
    pub(super) async fn chain(
        &self,
        plan: &Plan,
        credentials: Option<&Credentials>,
        json: Option<Vec<u8>>,
        per_request: Option<Duration>,
    ) -> Result<Exchanged, Error> {
        let Prepared {
            method,
            mut headers,
            form,
        } = prepare(plan, credentials, self.user_agent())?;
        let (mut form, content_type) = match json {
            Some(body) => (Some(body), JSON_CONTENT_TYPE),
            None => (form, FORM_CONTENT_TYPE),
        };
        let can_redirect = plan.follow_redirects && method == Method::Get;
        let mut url = parse_url(&plan.url)?;
        let origin_is_secure = url.scheme() == "https";
        let mut follows = 0;
        loop {
            let mut sent = headers.clone();
            if let Some(cookie) = self.jar.request_header(&url) {
                sent.insert(COOKIE, header_value(&cookie)?);
            }
            if form.is_some() {
                sent.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
            }
            let mut request = self
                .client
                .request(reqwest_method(method), self.routed(&url))
                .headers(sent);
            if let Some(body) = if can_redirect {
                form.clone()
            } else {
                form.take()
            } {
                request = request.body(body);
            }
            if let Some(limit) = per_request {
                request = request.timeout(limit);
            }
            let response = request.send().await.map_err(Error::from_reqwest)?;
            let set_cookie: Vec<String> = response
                .headers()
                .get_all(SET_COOKIE)
                .iter()
                .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
                .collect();
            self.jar.save_response(&url, &set_cookie)?;
            if !can_redirect || !is_redirect(response.status().as_u16()) {
                return Ok(Exchanged { response, url });
            }
            if follows == MAX_REDIRECTS {
                return Err(Error::TooManyRedirects);
            }
            follows += 1;
            let location = response
                .headers()
                .get(LOCATION)
                .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned());
            let next = redirect_target(&url, location.as_deref())?;
            if origin_is_secure && next.scheme() != "https" {
                return Ok(Exchanged { response, url });
            }
            if next.origin() != url.origin() {
                // Rebuilt rather than removed from, which would reorder the
                // remaining headers.
                headers = headers
                    .iter()
                    .filter(|(name, _)| **name != AUTHORIZATION)
                    .map(|(name, value)| (name.clone(), value.clone()))
                    .collect();
            }
            url = next;
        }
    }
}

fn reqwest_method(method: Method) -> reqwest::Method {
    match method {
        Method::Get => reqwest::Method::GET,
        Method::Post => reqwest::Method::POST,
    }
}

#[cfg(test)]
mod tests;
