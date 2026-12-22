//! The request of a plan: its headers, form body and method.

use ehviewer_net::cookie::codec::encode_url_parameter;
use ehviewer_net::exchange::{FieldValue, Method, Plan};
use ehviewer_net::http_defaults::{ACCEPT, ACCEPT_LANGUAGE};
use reqwest::header::{self, HeaderMap, HeaderName, HeaderValue};

use crate::credentials::Credentials;
use crate::error::Error;

/// The `Content-Type` of a form body.
pub(super) const FORM_CONTENT_TYPE: &str = "application/x-www-form-urlencoded; charset=UTF-8";

/// The `Content-Type` of a JSON body.
pub(super) const JSON_CONTENT_TYPE: &str = "application/json";

/// What a plan sends, before any hop adds its `Cookie`.
pub(super) struct Prepared {
    pub(super) method: Method,
    /// In send order: `Referer`, `Origin`, the plan's `Accept`,
    /// `Authorization`, the default `Accept` of a plan without one,
    /// `Accept-Language` and `User-Agent`.
    pub(super) headers: HeaderMap,
    pub(super) form: Option<Vec<u8>>,
}

/// Builds the headers and form body of `plan`; `Accept` is Chrome's unless the
/// plan has one.
///
/// # Errors
/// [`Error::MissingCredentials`] when a field wants the user name or password
/// and `credentials` is `None`, and [`Error::InvalidHeader`] for a value that
/// cannot be sent, a missing `user_agent` included.
pub(super) fn prepare(
    plan: &Plan,
    credentials: Option<&Credentials>,
    user_agent: Option<&HeaderValue>,
) -> Result<Prepared, Error> {
    let form = match plan.method {
        Method::Get => None,
        Method::Post => Some(form_body(plan, credentials)?),
    };
    let mut headers = HeaderMap::with_capacity(8);
    let mut put = |name: HeaderName, value: &str| -> Result<(), Error> {
        headers.insert(name, header_value(value)?);
        Ok(())
    };
    if let Some(referer) = &plan.referer {
        put(header::REFERER, referer)?;
    }
    if let Some(origin) = &plan.origin {
        put(header::ORIGIN, origin)?;
    }
    if let Some(accept) = &plan.accept {
        put(header::ACCEPT, accept)?;
    }
    if let Some(token) = credentials.and_then(Credentials::bearer_token) {
        headers.insert(
            header::AUTHORIZATION,
            header_value(&format!("Bearer {token}"))?,
        );
    }
    if plan.accept.is_none() {
        headers.insert(header::ACCEPT, HeaderValue::from_static(ACCEPT));
    }
    headers.insert(
        header::ACCEPT_LANGUAGE,
        HeaderValue::from_static(ACCEPT_LANGUAGE),
    );
    headers.insert(
        header::USER_AGENT,
        user_agent.ok_or(Error::InvalidHeader)?.clone(),
    );
    Ok(Prepared {
        method: plan.method,
        headers,
        form,
    })
}

/// A header value of `text`'s bytes.
pub(super) fn header_value(text: &str) -> Result<HeaderValue, Error> {
    HeaderValue::from_bytes(text.as_bytes()).map_err(|_| Error::InvalidHeader)
}

fn form_body(plan: &Plan, credentials: Option<&Credentials>) -> Result<Vec<u8>, Error> {
    let mut pairs = Vec::with_capacity(plan.form.len());
    for field in &plan.form {
        let value = match &field.value {
            FieldValue::Text(text) => text.as_str(),
            FieldValue::Username => credentials.ok_or(Error::MissingCredentials)?.username(),
            FieldValue::Password => credentials.ok_or(Error::MissingCredentials)?.password(),
        };
        pairs.push(format!(
            "{}={}",
            encode_url_parameter(&field.name, true),
            encode_url_parameter(value, true)
        ));
    }
    Ok(pairs.join("&").into_bytes())
}

#[cfg(test)]
mod tests;
