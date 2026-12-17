//! Gallery-list state interpretation from URL text.
//!
//! The text is read as an absolute URL on one of the two gallery hosts; its
//! first two path segments and the first value of each relevant query field
//! form the [`GalleryListUrlSnapshot`] that
//! [`list_url_parser`](crate::gallery::list_url_parser) interprets. Input is never
//! logged or copied into errors.

use percent_encoding::percent_decode_str;
use url::Url;

use crate::gallery::Error;
use crate::gallery::list_url_parser::{
    GalleryListUrlParameters, GalleryListUrlSnapshot, GalleryListUrlState, parse as parse_snapshot,
};

const HOSTS: [&str; 2] = ["e-hentai.org", "exhentai.org"];
const SEGMENTS: usize = 2;

/// Interprets `url` as a gallery-list URL.
///
/// Returns `None` when the text is not an absolute URL, its host is not a
/// gallery host, or the list grammar rejects it.
///
/// # Errors
///
/// [`Error::Invalid`] for an invalid second-stage percent escape in an
/// uploader or tag value.
pub fn parse(url: &str) -> Result<Option<GalleryListUrlState>, Error> {
    let Ok(url) = Url::parse(url) else {
        return Ok(None);
    };
    if !url.host_str().is_some_and(|host| HOSTS.contains(&host)) {
        return Ok(None);
    }
    parse_snapshot(&snapshot(&url))
}

fn snapshot(url: &Url) -> GalleryListUrlSnapshot {
    let segments = if url.path() == "/" {
        Vec::new()
    } else {
        url.path_segments()
            .into_iter()
            .flatten()
            .take(SEGMENTS)
            .map(|segment| percent_decode_str(segment).decode_utf8_lossy().into_owned())
            .collect()
    };
    let first = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    GalleryListUrlSnapshot {
        segments,
        parameters: GalleryListUrlParameters {
            image_hash: first("f_shash"),
            previous: first("prev"),
            next: first("next"),
            seek: first("seek"),
            range: first("range"),
            excluded_categories: first("f_cats"),
            search: first("f_search"),
            advanced_search: first("advsearch"),
            search_name: first("f_sh"),
            search_tags: first("f_sto"),
            search_description: first("f_sfl"),
            search_torrent_filenames: first("f_sfu"),
            search_low_power_tags: first("f_sft"),
            minimum_rating: first("f_srdd"),
            page_from: first("f_spf"),
            page_to: first("f_spt"),
            toplist: first("tl"),
            toplist_page: first("p"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::gallery::Error;

    fn state(url: &str) -> crate::gallery::list_url_parser::GalleryListUrlState {
        parse(url).unwrap().expect("a list URL")
    }

    #[test]
    fn the_root_and_a_category_are_lists() {
        assert_eq!(state("https://e-hentai.org/").mode, 0);
        assert_eq!(state("https://exhentai.org").category, -1);
        assert_eq!(state("https://e-hentai.org/doujinshi").category, 2);
    }

    #[test]
    fn query_fields_are_decoded_and_the_first_value_wins() {
        let list = state("https://e-hentai.org/?f_search=a+b%26c&f_search=other&next=7&range=3");
        assert_eq!(list.keyword.as_deref(), Some("a b&c"));
        assert_eq!(list.next.as_deref(), Some("7"));
        assert_eq!(list.range, 3);
    }

    #[test]
    fn image_hash_makes_an_image_search() {
        let list = state("https://exhentai.org/?f_shash=0123abcd&fs_similar=1");
        assert_eq!(list.mode, 4);
        assert_eq!(list.image_hash.as_deref(), Some("0123abcd"));
    }

    #[test]
    fn uploader_and_tag_paths_decode_in_two_stages() {
        let uploader = state("https://e-hentai.org/uploader/some+one%20x/2/ignored");
        assert_eq!(
            (uploader.mode, uploader.keyword.as_deref()),
            (1, Some("some one x"))
        );
        let tag = state("https://e-hentai.org/tag/female%3Acat");
        assert_eq!((tag.mode, tag.keyword.as_deref()), (2, Some("female:cat")));
        let twice = state("https://e-hentai.org/tag/a%2520b");
        assert_eq!(twice.keyword.as_deref(), Some("a b"));
    }

    #[test]
    fn a_bad_second_stage_escape_is_an_error() {
        assert!(matches!(
            parse("https://e-hentai.org/tag/a%25zz"),
            Err(Error::Invalid(_))
        ));
    }

    #[test]
    fn toplists_read_their_fields() {
        let list = state("https://e-hentai.org/toplist.php?tl=15&p=2");
        assert_eq!(
            (list.mode, list.keyword.as_deref(), list.seek.as_deref()),
            (6, Some("15"), Some("2"))
        );
        assert_eq!(
            parse("https://e-hentai.org/toplist.php?tl=99").unwrap(),
            None
        );
    }

    #[test]
    fn other_hosts_relative_text_and_unknown_paths_are_not_lists() {
        for text in [
            "https://example.org/",
            "e-hentai.org/",
            "",
            "https://e-hentai.org/g/1/0123456789/",
            "mailto:someone@e-hentai.org",
        ] {
            assert_eq!(parse(text).unwrap(), None, "{text}");
        }
    }
}
