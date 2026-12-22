//! Gallery-token API response parsing.
//!
//! This module owns the remote JSON response grammar. Returned tokens are
//! sensitive capabilities and are never copied into errors or logs.

use ehviewer_domain::contracts::GalleryToken;

use crate::Error;
use serde::Deserialize;
use serde_json::Value;

const INVALID_RESPONSE: &str = "Gallery token response is invalid";
const REQUEST_FAILED: &str = "Gallery token request failed";

/// Returns the first gallery token from an API response.
///
/// The complete `tokenlist` is decoded before the first entry is selected, so a
/// malformed later item still rejects the success shape. Unknown fields are
/// ignored. The source `gid` must fit in a signed 64-bit integer but is otherwise
/// ignored. Empty and opaque token strings are
/// preserved without unevidenced format checks.
///
/// # Errors
///
/// Returns a fixed [`Error::Invalid`] for source-declared failures or malformed
/// JSON. Response text, service messages, and gallery tokens are never included
/// in the error.
pub fn parse(input: &str) -> Result<GalleryToken, Error> {
    let value: Value = serde_json::from_str(input).map_err(|_| invalid_response())?;
    if !value.is_object() {
        return Err(invalid_response());
    }

    if let Ok(response) = TokenResponse::deserialize(&value)
        && let Some(item) = response.token_list.into_iter().next()
    {
        return Ok(GalleryToken { token: item.token });
    }

    Err(classify_failure(&value))
}

fn classify_failure(value: &Value) -> Error {
    if FailureResponse::deserialize(value).is_ok() {
        Error::Invalid(REQUEST_FAILED.to_owned())
    } else {
        invalid_response()
    }
}

fn invalid_response() -> Error {
    Error::Invalid(INVALID_RESPONSE.to_owned())
}

#[derive(Deserialize)]
struct TokenResponse {
    #[serde(rename = "tokenlist")]
    token_list: Vec<TokenItem>,
}

#[derive(Deserialize)]
struct TokenItem {
    #[serde(rename = "gid")]
    _gallery_id: i64,
    token: String,
}

#[derive(Deserialize)]
struct FailureResponse {
    #[serde(default, rename = "error")]
    _error: Option<String>,
    #[serde(default, rename = "tagpane")]
    _tag_pane: Option<String>,
}

#[cfg(test)]
mod tests;
