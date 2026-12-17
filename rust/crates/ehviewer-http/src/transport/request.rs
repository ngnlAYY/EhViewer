//! The request of a plan: its headers, form body and method.

use ehviewer_net::cookie::codec::encode_url_parameter;
use ehviewer_net::exchange::{FieldValue, Method, Plan};
use ehviewer_net::http_defaults::request_edits;

use crate::credentials::Credentials;
use crate::error::Error;
use crate::headers::request::RequestHeaders;

/// The `Content-Type` of a form body.
pub(super) const FORM_CONTENT_TYPE: &str = "application/x-www-form-urlencoded; charset=UTF-8";

/// The `Content-Type` of a JSON body.
pub(super) const JSON_CONTENT_TYPE: &str = "application/json";

/// What a plan sends, before any hop adds its `Cookie`.
pub(super) struct Prepared {
    pub(super) method: Method,
    /// `Referer` and `Origin`, then the default edits.
    pub(super) headers: RequestHeaders,
    pub(super) form: Option<Vec<u8>>,
}

/// Builds the headers and form body of `plan`.
///
/// # Errors
/// [`Error::MissingCredentials`] when a field wants the user name or password
/// and `credentials` is `None`.
pub(super) fn prepare(
    plan: &Plan,
    credentials: Option<&Credentials>,
    chrome_version: &str,
    desktop_site: bool,
) -> Result<Prepared, Error> {
    let mut headers = RequestHeaders::default();
    if let Some(referer) = &plan.referer {
        headers.append("Referer", referer);
    }
    if let Some(origin) = &plan.origin {
        headers.append("Origin", origin);
    }
    if let Some(accept) = &plan.accept {
        headers.append("Accept", accept);
    }
    if let Some(token) = credentials.and_then(Credentials::bearer_token) {
        headers.append("Authorization", &format!("Bearer {token}"));
    }
    let edits = request_edits(
        chrome_version,
        desktop_site,
        headers.contains("Accept"),
        headers.values("Accept-Language"),
    );
    for edit in &edits {
        headers.apply(edit);
    }
    let form = match plan.method {
        Method::Get => None,
        Method::Post => Some(form_body(plan, credentials)?),
    };
    Ok(Prepared {
        method: plan.method,
        headers,
        form,
    })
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
