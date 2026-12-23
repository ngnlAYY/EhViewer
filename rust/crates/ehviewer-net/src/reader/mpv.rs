//! Gallery multi-page-viewer token parsing.
//!
//! This module owns only the source response grammar. Tokens are sensitive
//! path capabilities and are never copied into errors or logs.

use crate::error::invalid;
use ehviewer_domain::contracts::MpvTokens;
use serde_json::{Map, Value};

use crate::Error;

const IMAGE_LIST_MARKER: &str = "var imagelist = ";
const INVALID_IMAGE_LIST: &str = "MPV image list is invalid";

/// Extracts the first MPV image-list assignment and returns its page tokens.
///
/// Source order, duplicate tokens, empty strings, and unknown item fields are
/// preserved. The exact case-sensitive marker is required; markerless input is
/// rejected.
///
/// # Errors
///
/// Returns a sanitized [`Error::Other`] when the marker or terminating
/// semicolon is missing, the JSON shape is invalid, or any item lacks a string
/// `k` field. Response text and tokens are never included in the error.
pub fn parse(input: &str) -> Result<MpvTokens, Error> {
    let json_start = input
        .find(IMAGE_LIST_MARKER)
        .map(|index| index + IMAGE_LIST_MARKER.len())
        .ok_or_else(invalid_image_list)?;
    let json_end = input[json_start..]
        .find(';')
        .map(|offset| json_start + offset)
        .ok_or_else(invalid_image_list)?;
    let items: Vec<Map<String, Value>> =
        serde_json::from_str(&input[json_start..json_end]).map_err(|_| invalid_image_list())?;
    let tokens = items
        .into_iter()
        .map(|item| {
            item.get("k")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(invalid_image_list)
        })
        .collect::<Result<_, _>>()?;
    Ok(MpvTokens { tokens })
}

fn invalid_image_list() -> Error {
    invalid(INVALID_IMAGE_LIST)
}

#[cfg(test)]
mod tests;
