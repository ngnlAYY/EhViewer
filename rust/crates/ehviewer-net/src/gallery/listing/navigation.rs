//! Gallery detail and reader-page navigation URL interpretation.
//!
//! This module owns the URL grammar for detail and single-page gallery
//! navigation: strict matching requires the scheme, host and path prefix, loose
//! matching searches free text. It performs no navigation. Input URLs and tokens
//! are never included in errors or logs.

use ehviewer_domain::destination::{GalleryRef, PageRef};

/// The gallery a detail or multi-page-viewer URL names by its ID and token.
///
/// With `strict` the scheme, host and path prefix are required; otherwise the
/// identifier and token are searched anywhere in the text. Returns `None` when
/// the grammar does not match.
#[must_use]
pub fn detail(input: &str, strict: bool) -> Option<GalleryRef> {
    let pattern = if strict {
        regex!(
            r"https?://(?:exhentai\.org|e-hentai\.org(?:/lofi)?)/(?:g|mpv)/([0-9]+)/([0-9a-f]{10})"
        )
    } else {
        regex!(r"([0-9]+)/([0-9a-f]{10})(?:[^0-9a-f]|$)")
    };
    let captures = pattern.captures(input)?;
    Some(GalleryRef {
        gid: captures.get(1)?.as_str().parse().ok()?,
        token: captures.get(2)?.as_str().to_owned(),
    })
}

/// The reader page a single-page URL names by its page token, gallery ID and
/// page number; `strict` is as for [`detail`].
#[must_use]
pub fn page(input: &str, strict: bool) -> Option<PageRef> {
    let pattern = if strict {
        regex!(
            r"https?://(?:exhentai\.org|e-hentai\.org(?:/lofi)?)/s/([0-9a-f]{10})/([0-9]+)-([0-9]+)"
        )
    } else {
        regex!(r"([0-9a-f]{10})/([0-9]+)-([0-9]+)")
    };
    let captures = pattern.captures(input)?;
    let number: i32 = captures.get(3)?.as_str().parse().ok()?;
    Some(PageRef {
        token: captures.get(1)?.as_str().to_owned(),
        gid: captures.get(2)?.as_str().parse().ok()?,
        page_index: number.checked_sub(1)?,
    })
}

#[cfg(test)]
mod tests;
