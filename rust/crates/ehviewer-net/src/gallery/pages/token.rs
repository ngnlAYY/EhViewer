//! Gallery-token API response parsing.
//!
//! Returned tokens are sensitive capabilities and are never copied into errors
//! or logs.

use ehviewer_domain::contracts::GalleryToken;

use crate::Error;
use serde::Deserialize;
use serde_json::Value;

const INVALID_RESPONSE: &str = "Gallery token response is invalid";
const REQUEST_FAILED: &str = "Gallery token request failed";

/// Returns the first gallery token from an API response.
///
/// The whole `tokenlist` must decode, each entry with a 64-bit `gid` and a string
/// `token`, so a malformed later entry rejects the response. The token is returned
/// as it is, even when empty.
///
/// # Errors
///
/// Returns a fixed [`Error::Other`] for source-declared failures or malformed
/// JSON.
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
        Error::Other(REQUEST_FAILED.to_owned())
    } else {
        invalid_response()
    }
}

fn invalid_response() -> Error {
    Error::Other(INVALID_RESPONSE.to_owned())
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
