//! Gallery detail and reader-page navigation URL interpretation.
//!
//! This module owns the URL grammar for detail and single-page gallery
//! navigation: strict matching requires the scheme, host and path prefix, loose
//! matching searches free text. It performs no navigation. Input URLs and tokens
//! are never included in errors or logs.

/// Navigation grammar to apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryNavigationTarget {
    /// Gallery detail or multi-page-viewer URL containing a gallery ID and token.
    Detail,
    /// Single reader-page URL containing a page token, gallery ID, and page number.
    Page,
}

/// A matched navigation target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GalleryNavigation {
    /// A gallery detail or multi-page-viewer target.
    Detail {
        /// Signed gallery identifier.
        gid: i64,
        /// Ten-character lowercase hexadecimal gallery token.
        token: String,
    },
    /// A single reader-page target.
    Page {
        /// Signed gallery identifier.
        gid: i64,
        /// Ten-character lowercase hexadecimal page token.
        token: String,
        /// Zero-based reader page index.
        page_index: i32,
    },
}

/// Interprets `input` with the grammar selected by `target`.
///
/// With `strict` the scheme, host and path prefix are required; otherwise the
/// gallery identifier and token are searched anywhere in the text. Returns `None`
/// when the grammar does not match.
#[must_use]
pub fn parse(
    target: GalleryNavigationTarget,
    input: &str,
    strict: bool,
) -> Option<GalleryNavigation> {
    match target {
        GalleryNavigationTarget::Detail => parse_detail(input, strict),
        GalleryNavigationTarget::Page => parse_page(input, strict),
    }
}

fn parse_detail(input: &str, strict: bool) -> Option<GalleryNavigation> {
    let pattern = if strict {
        regex!(
            r"https?://(?:exhentai\.org|e-hentai\.org(?:/lofi)?)/(?:g|mpv)/([0-9]+)/([0-9a-f]{10})"
        )
    } else {
        regex!(r"([0-9]+)/([0-9a-f]{10})(?:[^0-9a-f]|$)")
    };
    let captures = pattern.captures(input)?;
    let gid = capture_i64(&captures, 1)?;
    let token = captures.get(2)?.as_str().to_owned();
    Some(GalleryNavigation::Detail { gid, token })
}

fn parse_page(input: &str, strict: bool) -> Option<GalleryNavigation> {
    let pattern = if strict {
        regex!(
            r"https?://(?:exhentai\.org|e-hentai\.org(?:/lofi)?)/s/([0-9a-f]{10})/([0-9]+)-([0-9]+)"
        )
    } else {
        regex!(r"([0-9a-f]{10})/([0-9]+)-([0-9]+)")
    };
    let captures = pattern.captures(input)?;
    let token = captures.get(1)?.as_str().to_owned();
    let gid = capture_i64(&captures, 2)?;
    let page_index = capture_i32(&captures, 3)?.checked_sub(1)?;
    Some(GalleryNavigation::Page {
        gid,
        token,
        page_index,
    })
}

fn capture_i64(captures: &regex_lite::Captures<'_>, index: usize) -> Option<i64> {
    captures.get(index)?.as_str().parse().ok()
}

fn capture_i32(captures: &regex_lite::Captures<'_>, index: usize) -> Option<i32> {
    captures.get(index)?.as_str().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::{GalleryNavigation, GalleryNavigationTarget, parse};

    fn detail(gid: i64, token: &str) -> GalleryNavigation {
        GalleryNavigation::Detail {
            gid,
            token: token.to_owned(),
        }
    }

    fn page(gid: i64, token: &str, page_index: i32) -> GalleryNavigation {
        GalleryNavigation::Page {
            gid,
            token: token.to_owned(),
            page_index,
        }
    }

    #[test]
    fn parses_strict_detail_and_multi_page_urls_for_supported_hosts() {
        for (input, gid, token) in [
            ("https://e-hentai.org/g/42/0123456789", 42, "0123456789"),
            ("http://exhentai.org/mpv/7/abcdef0123", 7, "abcdef0123"),
            (
                "prefix https://e-hentai.org/lofi/g/9/aaaaaaaaaa?ignored=1 suffix",
                9,
                "aaaaaaaaaa",
            ),
        ] {
            assert_eq!(
                parse(GalleryNavigationTarget::Detail, input, true),
                Some(detail(gid, token))
            );
        }
    }

    #[test]
    fn parses_strict_reader_pages_with_zero_based_indices() {
        for (input, gid, token, page_index) in [
            (
                "https://e-hentai.org/s/0123456789/42-1",
                42,
                "0123456789",
                0,
            ),
            (
                "http://exhentai.org/s/abcdef0123/7-0/trailing",
                7,
                "abcdef0123",
                -1,
            ),
            (
                "prefix https://e-hentai.org/lofi/s/aaaaaaaaaa/9-2147483647 suffix",
                9,
                "aaaaaaaaaa",
                i32::MAX - 1,
            ),
            (
                "https://e-hentai.org/s/0123456789/42-3",
                42,
                "0123456789",
                2,
            ),
        ] {
            assert_eq!(
                parse(GalleryNavigationTarget::Page, input, true),
                Some(page(gid, token, page_index))
            );
        }
    }

    #[test]
    fn preserves_loose_search_and_detail_token_boundary_behavior() {
        assert_eq!(
            parse(
                GalleryNavigationTarget::Detail,
                "prefix 00042/abcdef0123! suffix",
                false
            ),
            Some(detail(42, "abcdef0123"))
        );
        assert_eq!(
            parse(
                GalleryNavigationTarget::Page,
                "prefix 0123456789/42-12 trailing",
                false
            ),
            Some(page(42, "0123456789", 11))
        );
        assert_eq!(
            parse(GalleryNavigationTarget::Detail, "42/abcdef01234", false),
            None
        );
        assert_eq!(parse(GalleryNavigationTarget::Detail, "", false), None);
    }

    #[test]
    fn returns_none_for_wrong_shapes_hosts_case_and_numeric_overflow() {
        for (target, input) in [
            (
                GalleryNavigationTarget::Detail,
                "https://example.com/g/42/0123456789",
            ),
            (
                GalleryNavigationTarget::Detail,
                "https://e-hentai.org/g/42/ABCDEF0123",
            ),
            (
                GalleryNavigationTarget::Detail,
                "https://e-hentai.org/g/9223372036854775808/0123456789",
            ),
            (
                GalleryNavigationTarget::Page,
                "https://e-hentai.org/g/42/0123456789",
            ),
            (
                GalleryNavigationTarget::Page,
                "https://e-hentai.org/s/0123456789/42-2147483648",
            ),
        ] {
            assert_eq!(parse(target, input, true), None);
        }
    }
}
