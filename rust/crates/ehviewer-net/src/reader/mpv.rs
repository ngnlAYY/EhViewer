//! Gallery multi-page-viewer token parsing.
//!
//! Tokens are sensitive path capabilities: they are never copied into errors
//! or logs.

use crate::error::invalid;
use ehviewer_domain::contracts::MpvTokens;
use serde_json::{Map, Value};

use crate::Error;

const IMAGE_LIST_MARKER: &str = "var imagelist = ";
const INVALID_IMAGE_LIST: &str = "MPV image list is invalid";

/// Extracts the first MPV image-list assignment and returns its page tokens.
///
/// Source order, duplicate tokens and empty strings are preserved; other item
/// fields are ignored.
///
/// # Errors
///
/// Returns [`Error::Other`] when the case-sensitive marker or the terminating
/// semicolon is missing, the JSON shape is invalid, or any item lacks a string
/// `k` field.
pub fn parse(input: &str) -> Result<MpvTokens, Error> {
    let json_start = input
        .find(IMAGE_LIST_MARKER)
        .map(|index| index + IMAGE_LIST_MARKER.len())
        .ok_or_else(invalid_image_list)?;
    let list = &input[json_start..];
    // The JSON reader finds the end of the list: a file name in it may hold `;`.
    let mut values =
        serde_json::Deserializer::from_str(list).into_iter::<Vec<Map<String, Value>>>();
    let items = values
        .next()
        .and_then(Result::ok)
        .ok_or_else(invalid_image_list)?;
    if !list[values.byte_offset()..].trim_start().starts_with(';') {
        return Err(invalid_image_list());
    }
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
