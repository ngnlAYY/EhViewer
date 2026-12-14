use super::*;

fn plan_of(request: &GalleryRequest) -> GalleryRequestPlan {
    build(GallerySite::Public, request)
}

fn show_page(index: i32, show_key: Option<&str>, previous: Option<&str>) -> GalleryRequest {
    GalleryRequest::ShowPage {
        gid: 7,
        token: "abc".into(),
        index,
        show_key: show_key.map(str::to_owned),
        previous_token: previous.map(str::to_owned),
    }
}

fn url_of(navigation: &Navigation) -> String {
    navigation_url(GallerySite::Public, navigation)
}

#[test]
fn navigation_urls_encode_opaque_values_exactly() {
    const TOKEN: &str = "a b/+%#?中文😀";
    const ALPHABET: &str = ":@!$&'()*+,;=-._~[]\\\r\n";
    let cases = [
        (
            GallerySite::ExHentai,
            Navigation::AddFavorites {
                gid: i64::MIN,
                token: TOKEN.into(),
            },
            "https://exhentai.org/gallerypopups.php?gid=-9223372036854775808&t=a+b%2F%2B%25%23%3F%E4%B8%AD%E6%96%87%F0%9F%98%80&act=addfav",
        ),
        (
            GallerySite::Public,
            Navigation::Torrent {
                gid: i64::MAX,
                token: TOKEN.into(),
            },
            "https://e-hentai.org/gallerytorrents.php?gid=9223372036854775807&t=a+b%2F%2B%25%23%3F%E4%B8%AD%E6%96%87%F0%9F%98%80",
        ),
        (
            GallerySite::Public,
            Navigation::Tracker { gid: -7, key: None },
            "https://ehtracker.org/-7/announce",
        ),
        (
            GallerySite::ExHentai,
            Navigation::Tracker {
                gid: -7,
                key: Some(String::new()),
            },
            "https://ehtracker.org/-7//announce",
        ),
        (
            GallerySite::Public,
            Navigation::Tracker {
                gid: i64::MIN,
                key: Some(TOKEN.into()),
            },
            "https://ehtracker.org/-9223372036854775808/a%20b%2F+%25%23%3F%E4%B8%AD%E6%96%87%F0%9F%98%80/announce",
        ),
        (
            GallerySite::Public,
            Navigation::TagDefinition {
                tag: "a b/+%#?中文😀\t\n".into(),
            },
            "https://ehwiki.org/wiki/a_b/+%#?中文😀\t\n",
        ),
        (
            GallerySite::Public,
            Navigation::AddFavorites {
                gid: 0,
                token: String::new(),
            },
            "https://e-hentai.org/gallerypopups.php?gid=0&t=&act=addfav",
        ),
        (
            GallerySite::ExHentai,
            Navigation::Torrent {
                gid: -1,
                token: String::new(),
            },
            "https://exhentai.org/gallerytorrents.php?gid=-1&t=",
        ),
        (
            GallerySite::Public,
            Navigation::Torrent {
                gid: 7,
                token: ALPHABET.into(),
            },
            "https://e-hentai.org/gallerytorrents.php?gid=7&t=%3A%40%21%24%26%27%28%29%2A%2B%2C%3B%3D-._~%5B%5D%5C%0D%0A",
        ),
        (
            GallerySite::ExHentai,
            Navigation::Tracker {
                gid: i64::MAX,
                key: Some(ALPHABET.into()),
            },
            "https://ehtracker.org/9223372036854775807/:@!$&'()*+,;=-._~%5B%5D%5C%0D%0A/announce",
        ),
        (
            GallerySite::ExHentai,
            Navigation::TagDefinition { tag: String::new() },
            "https://ehwiki.org/wiki/",
        ),
        (
            GallerySite::Public,
            Navigation::TagDefinition {
                tag: "  a\u{a0}b\u{3000}c  ".into(),
            },
            "https://ehwiki.org/wiki/__a\u{a0}b\u{3000}c__",
        ),
    ];
    for (site, navigation, expected) in cases {
        assert_eq!(navigation_url(site, &navigation), expected);
    }
}

#[test]
fn wiki_urls_keep_non_ascii_characters_and_replace_only_ascii_spaces() {
    let navigation = Navigation::TagDefinition {
        tag: " a/+%#? \u{1f600}\u{3000}".into(),
    };
    assert_eq!(
        url_of(&navigation),
        "https://ehwiki.org/wiki/_a/+%#?_\u{1f600}\u{3000}"
    );
}

#[test]
fn urls_keep_signed_indices_page_wrap_and_order() {
    let detail = |index, all_comments| Navigation::Detail {
        gid: 7,
        token: "abc".into(),
        index,
        all_comments,
    };
    assert_eq!(url_of(&detail(0, false)), "https://e-hentai.org/g/7/abc");
    assert_eq!(
        url_of(&detail(-2, true)),
        "https://e-hentai.org/g/7/abc?p=-2&hc=1"
    );
    assert_eq!(
        url_of(&detail(0, true)),
        "https://e-hentai.org/g/7/abc?hc=1"
    );
    let page = |index, nl: Option<&str>| Navigation::Page {
        gid: -7,
        token: "abc".into(),
        index,
        nl: nl.map(str::to_owned),
    };
    assert_eq!(
        url_of(&page(i32::MAX, None)),
        "https://e-hentai.org/s/abc/-7--2147483648"
    );
    assert!(!url_of(&page(i32::MAX, Some("  "))).contains('?'));
    assert!(url_of(&page(i32::MAX, Some("a b+&*~"))).ends_with("?nl=a+b%2B%26%2A~"));
    let mpv = |token: &str| Navigation::Mpv {
        gid: -7,
        token: token.into(),
    };
    assert_eq!(
        navigation_url(GallerySite::ExHentai, &mpv("abc")),
        "https://exhentai.org/mpv/-7/abc"
    );
    assert_eq!(
        navigation_url(GallerySite::ExHentai, &mpv("a b/?#[];%")),
        "https://exhentai.org/mpv/-7/a%20b%2F%3F%23%5B%5D;%25"
    );
}

#[test]
fn comments_keep_exact_text_field_order_and_new_or_edit_shape() {
    let comment = |comment_id| GalleryRequest::Comment {
        url: "https://e-hentai.org/g/7/abc".into(),
        comment: " x\n\"y\" ".into(),
        comment_id,
    };
    let plan = plan_of(&comment(None));
    assert_eq!(plan.form, [field("commenttext_new", " x\n\"y\" ")]);
    assert_eq!(plan.url, "https://e-hentai.org/g/7/abc");
    assert_eq!(
        plan.referer.as_deref(),
        Some("https://e-hentai.org/g/7/abc")
    );
    assert_eq!(plan.origin, "https://e-hentai.org");
    assert_eq!(
        plan_of(&comment(Some(0))).form,
        [
            field("commenttext_edit", " x\n\"y\" "),
            field("edit_comment", "0")
        ]
    );
    assert_eq!(plan_of(&comment(Some(-1))).form.len(), 1);
}

#[test]
fn showpage_rating_and_credentials_preserve_numeric_semantics() {
    let plan = plan_of(&show_page(0, None, None));
    assert_eq!(plan.referer, None);
    assert!(!plan.credentials);
    assert_eq!(plan.url, "https://api.e-hentai.org/api.php");
    assert_eq!(
        plan.body.as_deref(),
        Some(r#"{"method":"showpage","gid":7,"page":1,"imgkey":"abc","showkey":null}"#)
    );
    assert_eq!(
        plan_of(&show_page(2, Some("key"), Some("prev")))
            .referer
            .as_deref(),
        Some("https://e-hentai.org/s/prev/7-2")
    );
    assert_eq!(plan_of(&show_page(2, Some("key"), None)).referer, None);
    let plan = plan_of(&GalleryRequest::Rate {
        gid: 7,
        token: "abc".into(),
        rating: 2.01,
    });
    assert!(plan.credentials);
    assert_eq!(
        plan.referer.as_deref(),
        Some("https://e-hentai.org/g/7/abc")
    );
    assert_eq!(
        plan.body.as_deref(),
        Some(r#"{"method":"rategallery","gid":7,"token":"abc","rating":5}"#)
    );
    for (rating, expected) in [
        (f32::NAN, 0),
        (f32::INFINITY, i32::MAX),
        (f32::NEG_INFINITY, i32::MIN),
        (-0.0, 0),
        (-1.2, -2),
        (5.0, 10),
    ] {
        assert_eq!(rating_steps(rating), expected);
    }
}

#[test]
fn all_api_shapes_are_ordered_and_credential_free() {
    let plan = plan_of(&GalleryRequest::Metadata {
        identities: vec![
            RequestIdentity {
                gid: -1,
                token: "a b".into(),
            },
            RequestIdentity {
                gid: 7,
                token: "abc".into(),
            },
        ],
        referer: Some("referer".into()),
    });
    assert_eq!(
        plan.body.as_deref(),
        Some(r#"{"method":"gdata","gidlist":[[-1,"a b"],[7,"abc"]],"namespace":1}"#)
    );
    assert_eq!(plan.referer.as_deref(), Some("referer"));
    assert!(!plan.credentials);

    let plan = plan_of(&GalleryRequest::VoteComment {
        gid: 7,
        token: "abc".into(),
        comment_id: -8,
        vote: -1,
    });
    assert!(plan.credentials);
    assert_eq!(
        plan.body.as_deref(),
        Some(r#"{"method":"votecomment","gid":7,"token":"abc","comment_id":-8,"comment_vote":-1}"#)
    );

    let plan = plan_of(&GalleryRequest::VoteTag {
        gid: 7,
        token: "abc".into(),
        tags: "f:a,b".into(),
        vote: -1,
    });
    assert!(plan.credentials);
    assert_eq!(
        plan.body.as_deref(),
        Some(r#"{"method":"taggallery","gid":7,"token":"abc","tags":"f:a,b","vote":-1}"#)
    );

    let plan = build(
        GallerySite::ExHentai,
        &GalleryRequest::Token {
            gid: 7,
            token: "abc".into(),
            index: i32::MAX,
        },
    );
    assert_eq!(
        plan.body.as_deref(),
        Some(r#"{"method":"gtoken","pagelist":[[7,"abc",-2147483648]]}"#)
    );
    assert_eq!(plan.url, "https://s.exhentai.org/api.php");
    assert_eq!(plan.origin, "https://exhentai.org");
}

#[test]
fn uri_alphabets_are_stable() {
    assert_eq!(encode(":@!$&'()*+,;=-._~", true), ":@!$&'()*+,;=-._~");
    assert_eq!(encode("中文", false), "%E4%B8%AD%E6%96%87");
}

#[test]
fn gallery_urls_are_the_navigation_urls_at_index_zero() {
    for (site, origin) in [
        (GallerySite::Public, "https://e-hentai.org"),
        (GallerySite::ExHentai, "https://exhentai.org"),
    ] {
        assert_eq!(
            gallery_url(site, RequestKind::DetailUrl, 12, "a b"),
            format!("{origin}/g/12/a%20b")
        );
        assert_eq!(
            gallery_url(site, RequestKind::MpvUrl, 12, "abc"),
            format!("{origin}/mpv/12/abc")
        );
        assert_eq!(
            gallery_url(site, RequestKind::TorrentUrl, 12, "a b"),
            format!("{origin}/gallerytorrents.php?gid=12&t=a+b")
        );
        assert_eq!(
            gallery_url(site, RequestKind::AddFavoritesUrl, 12, "abc"),
            format!("{origin}/gallerypopups.php?gid=12&t=abc&act=addfav")
        );
    }
}
