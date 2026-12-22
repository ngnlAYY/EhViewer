use super::{GalleryListUrlState, interpret, parse};
use crate::Error;

/// Path segments and query fields, as the URL reader hands them over.
#[derive(Default)]
struct Parts {
    segments: Vec<String>,
    query: Vec<(&'static str, &'static str)>,
}

impl Parts {
    fn new(segments: &[&str], query: &[(&'static str, &'static str)]) -> Self {
        Self {
            segments: segments.iter().map(|&segment| segment.to_owned()).collect(),
            query: query.to_vec(),
        }
    }

    fn parse(&self) -> Result<Option<GalleryListUrlState>, Error> {
        interpret(&self.segments, |name| {
            self.query
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    fn state(&self) -> GalleryListUrlState {
        self.parse().expect("parts parse").expect("a list")
    }
}

#[test]
fn parses_root_image_search_and_complete_advanced_parameters() {
    let parts = Parts::new(
        &[],
        &[
            ("f_shash", "hash"),
            ("prev", "10"),
            ("next", "20"),
            ("seek", "2026-08-03"),
            ("range", "15"),
            ("f_cats", "767"),
            ("f_search", "cats"),
            ("advsearch", "1"),
            ("f_sh", "on"),
            ("f_sto", "on"),
            ("f_sfl", "on"),
            ("f_sfu", "on"),
            ("f_sft", "on"),
            ("f_srdd", "4"),
            ("f_spf", "10"),
            ("f_spt", "200"),
        ],
    );
    assert_eq!(
        parts.parse().expect("valid root parts should parse"),
        Some(GalleryListUrlState {
            mode: 4,
            previous: Some("10".to_owned()),
            next: Some("20".to_owned()),
            seek: Some("2026-08-03".to_owned()),
            range: 15,
            category: 256,
            keyword: Some("cats".to_owned()),
            image_hash: Some("hash".to_owned()),
            language: -1,
            advanced_search: 31,
            minimum_rating: 4,
            page_from: 10,
            page_to: 200,
        })
    );

    let state = Parts::new(&[], &[("f_shash", "")]).state();
    assert_eq!(state.mode, 4);
    assert_eq!(state.image_hash.as_deref(), Some(""));
}

#[test]
fn preserves_parameter_defaults_and_exact_advanced_markers() {
    let state = Parts::new(
        &[],
        &[
            ("range", "invalid"),
            ("f_cats", "2147483648"),
            ("advsearch", "01"),
            ("f_srdd", "5"),
        ],
    )
    .state();
    assert_eq!(state.range, 0);
    assert_eq!(state.category, -1);
    assert_eq!(state.advanced_search, -1);
    assert_eq!(state.minimum_rating, -1);

    let state = Parts::new(
        &[],
        &[
            ("advsearch", "1"),
            ("f_sh", "ON"),
            ("f_sto", "on"),
            ("f_srdd", "+5"),
            ("f_spf", "-2"),
            ("f_spt", "bad"),
        ],
    )
    .state();
    assert_eq!(state.advanced_search, 2);
    assert_eq!(state.minimum_rating, 5);
    assert_eq!(state.page_from, -2);
    assert_eq!(state.page_to, -1);

    for (excluded, expected) in [("0", 1023), ("1023", 0), ("-1", 0)] {
        let state = Parts::new(&[], &[("f_cats", excluded)]).state();
        assert_eq!(state.category, expected);
    }
}

#[test]
fn parses_named_paths_with_the_second_decode() {
    let state = Parts::new(
        &["uploader", "alice+%2520%E6%97%A5"],
        &[("f_search", "ignored replacement")],
    )
    .state();
    assert_eq!(state.mode, 1);
    assert_eq!(state.keyword.as_deref(), Some("alice %20日"));

    let state = Parts::new(&["tag", ""], &[]).state();
    assert_eq!(state.mode, 2);
    assert_eq!(state.keyword.as_deref(), Some(""));

    let state = Parts::new(&["tag", "%FF"], &[]).state();
    assert_eq!(state.keyword.as_deref(), Some("�"));

    assert_eq!(
        Parts::new(&["tag"], &[])
            .parse()
            .expect("missing tag value is unsupported"),
        None
    );
}

#[test]
fn accepts_only_supported_toplists_and_category_aliases() {
    for toplist in ["11", "12", "13", "15"] {
        let state = Parts::new(
            &["toplist.php"],
            &[
                ("tl", toplist),
                ("p", "2"),
                ("prev", "ignored"),
                ("f_search", "ignored"),
                ("advsearch", "1"),
                ("f_sh", "on"),
            ],
        )
        .state();
        assert_eq!(state.mode, 6);
        assert_eq!(state.keyword.as_deref(), Some(toplist));
        assert_eq!(state.seek.as_deref(), Some("2"));
        assert_eq!(state.previous, None);
        assert_eq!(state.advanced_search, -1);
    }
    for toplist in [None, Some("10"), Some("14"), Some("")] {
        let query: Vec<_> = toplist.map(|value| ("tl", value)).into_iter().collect();
        let parts = Parts::new(&["toplist.php"], &query);
        assert_eq!(parts.parse().expect("toplist shape should parse"), None);
    }

    let categories = [
        ("misc", 1),
        ("DOUJINSHI", 2),
        ("manga", 4),
        ("Artist CG Sets", 8),
        ("game cg", 16),
        ("Image Set", 32),
        ("cosplay", 64),
        ("ASIAN PORN", 128),
        ("non-h", 256),
        ("western", 512),
        ("private", 1024),
    ];
    for (name, expected) in categories {
        assert_eq!(Parts::new(&[name], &[]).state().category, expected);
    }
    for unsupported in ["unknown", "watched", "popular", ""] {
        let parts = Parts::new(&[unsupported], &[]);
        assert_eq!(parts.parse().expect("unsupported path should parse"), None);
    }
}

#[test]
fn invalid_second_stage_escapes_return_a_sanitized_error() {
    for invalid in ["%", "%1", "%GG", "%E6%ZZ"] {
        assert_eq!(
            Parts::new(&["tag", invalid], &[]).parse(),
            Err(Error::Invalid(
                "invalid encoded gallery-list path value".to_owned()
            ))
        );
    }
}

#[test]
fn tag_path_decodes_the_keyword_into_state() {
    assert_eq!(
        Parts::new(&["tag", "artist%3Aalice"], &[]).parse(),
        Ok(Some(GalleryListUrlState {
            mode: 2,
            previous: None,
            next: None,
            seek: None,
            range: 0,
            category: -1,
            keyword: Some("artist:alice".to_owned()),
            image_hash: None,
            language: -1,
            advanced_search: -1,
            minimum_rating: -1,
            page_from: -1,
            page_to: -1,
        }))
    );
}

fn url_state(url: &str) -> GalleryListUrlState {
    parse(url).unwrap().expect("a list URL")
}

#[test]
fn the_root_and_a_category_are_lists() {
    assert_eq!(url_state("https://e-hentai.org/").mode, 0);
    assert_eq!(url_state("https://exhentai.org").category, -1);
    assert_eq!(url_state("https://e-hentai.org/doujinshi").category, 2);
}

#[test]
fn query_fields_are_decoded_and_the_first_value_wins() {
    let list = url_state("https://e-hentai.org/?f_search=a+b%26c&f_search=other&next=7&range=3");
    assert_eq!(list.keyword.as_deref(), Some("a b&c"));
    assert_eq!(list.next.as_deref(), Some("7"));
    assert_eq!(list.range, 3);
}

#[test]
fn image_hash_makes_an_image_search() {
    let list = url_state("https://exhentai.org/?f_shash=0123abcd&fs_similar=1");
    assert_eq!(list.mode, 4);
    assert_eq!(list.image_hash.as_deref(), Some("0123abcd"));
}

#[test]
fn uploader_and_tag_paths_decode_in_two_stages() {
    let uploader = url_state("https://e-hentai.org/uploader/some+one%20x/2/ignored");
    assert_eq!(
        (uploader.mode, uploader.keyword.as_deref()),
        (1, Some("some one x"))
    );
    let tag = url_state("https://e-hentai.org/tag/female%3Acat");
    assert_eq!((tag.mode, tag.keyword.as_deref()), (2, Some("female:cat")));
    let twice = url_state("https://e-hentai.org/tag/a%2520b");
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
    let list = url_state("https://e-hentai.org/toplist.php?tl=15&p=2");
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
