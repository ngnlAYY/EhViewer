//! Token-free view of the gallery navigation parser.

use ehviewer_net::gallery::navigation::{GalleryNavigation, GalleryNavigationTarget, parse};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Grammar {
    #[default]
    Detail,
    Page,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Inspection {
    Detail { gid: i64 },
    Page { gid: i64, page_index: i32 },
    NoMatch,
}

pub(crate) fn inspect(input: &str, grammar: Grammar) -> Inspection {
    let target = match grammar {
        Grammar::Detail => GalleryNavigationTarget::Detail,
        Grammar::Page => GalleryNavigationTarget::Page,
    };
    match parse(target, input, true) {
        Some(GalleryNavigation::Detail { gid, .. }) => Inspection::Detail { gid },
        Some(GalleryNavigation::Page {
            gid, page_index, ..
        }) => Inspection::Page { gid, page_index },
        None => Inspection::NoMatch,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_and_mpv_links_keep_no_token() {
        for input in [
            "https://e-hentai.org/g/42/0123456789",
            "http://exhentai.org/mpv/42/0123456789",
        ] {
            let result = inspect(input, Grammar::Detail);
            assert_eq!(result, Inspection::Detail { gid: 42 });
            assert!(!format!("{result:?}").contains("0123456789"));
        }
    }

    #[test]
    fn page_numbers_become_zero_based_indices() {
        for (suffix, expected) in [("1", 0), ("12", 11), ("0", -1)] {
            let input = format!("https://e-hentai.org/s/0123456789/42-{suffix}");
            assert_eq!(
                inspect(&input, Grammar::Page),
                Inspection::Page {
                    gid: 42,
                    page_index: expected
                },
            );
        }
    }

    #[test]
    fn unsupported_hosts_wrong_grammar_empty_and_overflow_do_not_match() {
        for (input, grammar) in [
            ("", Grammar::Detail),
            ("https://example.com/g/42/0123456789", Grammar::Detail),
            ("https://e-hentai.org/g/42/0123456789", Grammar::Page),
            (
                "https://e-hentai.org/g/9223372036854775808/0123456789",
                Grammar::Detail,
            ),
        ] {
            assert_eq!(inspect(input, grammar), Inspection::NoMatch);
        }
    }

    #[test]
    fn links_inside_surrounding_text_match() {
        assert_eq!(
            inspect(
                "prefix https://e-hentai.org/g/42/0123456789 suffix",
                Grammar::Detail
            ),
            Inspection::Detail { gid: 42 },
        );
    }
}
