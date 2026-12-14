//! One exchange: the requests of a plan and its redirects.

use std::time::Duration;

use ehviewer_net::exchange::{Method, Plan};
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, SET_COOKIE};
use url::Url;

use super::Transport;
use super::location::{MAX_REDIRECTS, is_redirect, parse_url, redirect_target};
use super::request::{FORM_CONTENT_TYPE, JSON_CONTENT_TYPE, Prepared, prepare};
use crate::credentials::Credentials;
use crate::error::Error;
use crate::headers::request::RequestHeaders;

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
        client: &reqwest::Client,
        plan: &Plan,
        credentials: Option<&Credentials>,
        json: Option<&[u8]>,
        per_request: Option<Duration>,
    ) -> Result<Exchanged, Error> {
        let Prepared {
            method,
            mut headers,
            form,
        } = prepare(
            plan,
            credentials,
            &self.chrome_version,
            self.desktop_site.load(std::sync::atomic::Ordering::Relaxed),
        )?;
        let (form, content_type) = match json {
            Some(body) => (Some(body.to_vec()), JSON_CONTENT_TYPE),
            None => (form, FORM_CONTENT_TYPE),
        };
        let mut url = parse_url(&plan.url)?;
        let origin_is_secure = url.scheme() == "https";
        let mut follows = 0;
        loop {
            headers.set("Cookie", self.jar.request_header(&url).as_deref());
            let mut request = client
                .request(reqwest_method(method), self.routed(&url))
                .headers(header_map(
                    &headers,
                    form.is_some().then_some(content_type),
                )?);
            if let Some(body) = &form {
                request = request.body(body.clone());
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
            if !plan.follow_redirects
                || method != Method::Get
                || !is_redirect(response.status().as_u16())
            {
                return Ok(Exchanged { response, url });
            }
            if follows == MAX_REDIRECTS {
                return Err(Error::TooManyRedirects);
            }
            follows += 1;
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned());
            let next = redirect_target(&url, location.as_deref())?;
            if origin_is_secure && next.scheme() != "https" {
                return Ok(Exchanged { response, url });
            }
            if next.origin() != url.origin() {
                headers.remove("Authorization");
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

/// The header map in send order: the list, then the body's `Content-Type`.
fn header_map(
    headers: &RequestHeaders,
    content_type: Option<&'static str>,
) -> Result<HeaderMap, Error> {
    let mut map = HeaderMap::new();
    for (name, value) in headers.pairs() {
        let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| Error::InvalidHeader)?;
        let value = HeaderValue::from_bytes(value.as_bytes()).map_err(|_| Error::InvalidHeader)?;
        map.append(name, value);
    }
    if let Some(content_type) = content_type {
        map.append(CONTENT_TYPE, HeaderValue::from_static(content_type));
    }
    Ok(map)
}

#[cfg(test)]
mod tests;
