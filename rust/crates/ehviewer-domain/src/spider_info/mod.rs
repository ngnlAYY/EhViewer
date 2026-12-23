//! The download metadata file of a gallery directory.
//!
//! The file records the gallery id and token, the page count, the preview
//! page size and the page token of every page that is known. It is a CBOR
//! map with the fields `gid`, `token`, `pages`, `pTokenMap` and
//! `previewPerPage`; the token map and the preview size are omitted when
//! empty or unknown. A directory's file may instead hold the same data in a
//! line-based text form, which [`SpiderInfo::from_file`] reads as well.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The name of the metadata file in a download directory.
pub const FILE_NAME: &str = ".ehviewer";

/// The metadata file is malformed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Malformed;

impl std::fmt::Display for Malformed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("malformed download metadata")
    }
}

impl std::error::Error for Malformed {}

/// Reader metadata of one gallery; token rows are kept even before all pages
/// are known.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpiderInfo {
    /// Gallery id.
    pub gid: i64,
    /// Public gallery token.
    pub token: String,
    /// Declared page count.
    pub pages: i32,
    /// Zero-based page-token map; absent in the file means empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub p_token_map: BTreeMap<i32, String>,
    /// Preview page size; absent in the file means minus one.
    #[serde(
        default = "unknown_preview_size",
        skip_serializing_if = "is_unknown_preview_size"
    )]
    pub preview_per_page: i32,
}

const fn unknown_preview_size() -> i32 {
    -1
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip predicate requires a reference"
)]
fn is_unknown_preview_size(value: &i32) -> bool {
    *value == -1
}

impl SpiderInfo {
    /// Encodes the metadata file with every token row.
    #[must_use]
    #[allow(
        clippy::missing_panics_doc,
        reason = "the struct holds only primitive fields, which always serialize"
    )]
    pub fn to_cbor(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        ciborium::into_writer(self, &mut bytes)
            .expect("SpiderInfo primitives serialize infallibly");
        bytes
    }

    /// Decodes the CBOR form. Unknown fields are ignored and indefinite
    /// length maps are accepted.
    ///
    /// # Errors
    /// Returns [`Malformed`] when `bytes` is not a metadata map.
    pub fn from_cbor(bytes: &[u8]) -> Result<Self, Malformed> {
        let mut slice = bytes;
        let info = ciborium::from_reader(&mut slice).map_err(|_| Malformed)?;
        if slice.is_empty() {
            Ok(info)
        } else {
            Err(Malformed)
        }
    }

    /// Decodes a metadata file of a download directory: the CBOR form, or
    /// else the line-based text form.
    ///
    /// The text form has one value per line (lines end in `\n` or `\r\n`; an
    /// unterminated last line does not count): the third line is the gallery
    /// id, the fourth the token, the seventh the preview page size and the
    /// eighth the page count; the first, second, fifth and sixth are not
    /// read. Every following line is `<index> <token>`. Lines without a
    /// space and rows with an empty index or token are skipped, a later row
    /// replaces an earlier one with the same index, and the first row whose
    /// index is not a number ends the list.
    ///
    /// # Errors
    /// Returns [`Malformed`] when neither form matches.
    pub fn from_file(bytes: &[u8]) -> Result<Self, Malformed> {
        Self::from_cbor(bytes)
            .ok()
            .or_else(|| from_text(bytes))
            .ok_or(Malformed)
    }
}

fn from_text(bytes: &[u8]) -> Option<SpiderInfo> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut lines = text
        .split_inclusive('\n')
        .filter_map(|line| {
            line.strip_suffix('\n')
                .map(|line| line.strip_suffix('\r').unwrap_or(line))
        })
        .collect::<Vec<_>>()
        .into_iter();
    lines.next()?;
    lines.next()?;
    let gid = lines.next()?.parse().ok()?;
    let token = lines.next()?.to_owned();
    lines.next()?;
    lines.next()?;
    let preview_per_page = lines.next()?.parse().ok()?;
    let pages = lines.next()?.parse().ok()?;
    let mut info = SpiderInfo {
        gid,
        token,
        pages,
        p_token_map: BTreeMap::new(),
        preview_per_page,
    };
    for line in lines {
        if let Some((index, token)) = line.split_once(' ') {
            if index.is_empty() {
                continue;
            }
            let Ok(index) = index.parse() else {
                break;
            };
            if !token.is_empty() {
                info.p_token_map.insert(index, token.to_owned());
            }
        }
    }
    Some(info)
}

#[cfg(test)]
mod tests;
