use super::{
    Credential, ExchangeField, ExchangeKind, ExchangePlan, ExchangeRequest, Method, build_envelope,
};
use crate::gallery::GallerySite;
use ehviewer_domain::contracts::RustError;
use std::fmt::Write as _;

fn request(kind: ExchangeKind, site: GallerySite) -> ExchangeRequest {
    ExchangeRequest {
        version: 1,
        kind,
        site,
        url: None,
        referer: None,
        location: None,
        gid: 0,
        token: String::new(),
    }
}

fn with_url(kind: ExchangeKind, url: &str) -> ExchangeRequest {
    ExchangeRequest {
        url: Some(url.to_owned()),
        ..request(kind, GallerySite::Public)
    }
}

fn gallery(kind: ExchangeKind, site: GallerySite) -> ExchangeRequest {
    ExchangeRequest {
        gid: 12,
        token: "abc".to_owned(),
        ..request(kind, site)
    }
}

fn plan(request: &ExchangeRequest) -> ExchangePlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "exchange")
    );
    let plan = envelope.payload.expect("a plan");
    assert_eq!(plan.kind, request.kind);
    plan
}

/// Method, URL, `Referer`, `Origin`, redirects and attempts.
fn shape(plan: &ExchangePlan) -> (Method, &str, Option<&str>, Option<&str>, bool, u8) {
    (
        plan.method,
        plan.url.as_str(),
        plan.referer.as_deref(),
        plan.origin.as_deref(),
        plan.follow_redirects,
        plan.attempts,
    )
}

#[test]
fn fixed_pages_are_the_ehurl_constants() {
    for site in [GallerySite::Public, GallerySite::ExHentai] {
        for (kind, url, referer) in [
            (ExchangeKind::Home, "https://e-hentai.org/home.php", None),
            (
                ExchangeKind::Funds,
                "https://e-hentai.org/exchange.php?t=gp",
                None,
            ),
            (
                ExchangeKind::News,
                "https://e-hentai.org/news.php",
                Some("https://e-hentai.org"),
            ),
            (ExchangeKind::Forums, "https://forums.e-hentai.org/", None),
        ] {
            let plan = plan(&request(kind, site));
            assert_eq!(shape(&plan), (Method::Get, url, referer, None, true, 1));
            assert!(plan.form.is_empty());
        }
    }
}

#[test]
fn pages_read_by_url_send_the_site_referer() {
    for (site, origin) in [
        (GallerySite::Public, "https://e-hentai.org"),
        (GallerySite::ExHentai, "https://exhentai.org"),
    ] {
        for kind in [
            ExchangeKind::GalleryList,
            ExchangeKind::GalleryDetail,
            ExchangeKind::Previews,
            ExchangeKind::Favorites,
        ] {
            let request = ExchangeRequest {
                site,
                ..with_url(kind, "https://x.test/a?b=c d")
            };
            assert_eq!(
                shape(&plan(&request)),
                (
                    Method::Get,
                    "https://x.test/a?b=c d",
                    Some(origin),
                    None,
                    true,
                    1
                )
            );
        }
    }
}

#[test]
fn gallery_popups_and_pages_refer_to_the_detail_page() {
    assert_eq!(
        shape(&plan(&gallery(
            ExchangeKind::MultiPageViewer,
            GallerySite::ExHentai
        ))),
        (
            Method::Get,
            "https://exhentai.org/mpv/12/abc",
            Some("https://exhentai.org"),
            None,
            true,
            1
        )
    );
    assert_eq!(
        shape(&plan(&gallery(
            ExchangeKind::TorrentList,
            GallerySite::Public
        ))),
        (
            Method::Get,
            "https://e-hentai.org/gallerytorrents.php?gid=12&t=abc",
            Some("https://e-hentai.org/g/12/abc"),
            None,
            true,
            1
        )
    );
    assert_eq!(
        shape(&plan(&gallery(
            ExchangeKind::FavoriteNote,
            GallerySite::ExHentai
        ))),
        (
            Method::Get,
            "https://exhentai.org/gallerypopups.php?gid=12&t=abc&act=addfav",
            Some("https://exhentai.org/g/12/abc"),
            None,
            true,
            1
        )
    );
    let page = ExchangeRequest {
        url: Some("https://e-hentai.org/s/def/12-1".to_owned()),
        ..gallery(ExchangeKind::GalleryPage, GallerySite::Public)
    };
    assert_eq!(
        shape(&plan(&page)),
        (
            Method::Get,
            "https://e-hentai.org/s/def/12-1",
            Some("https://e-hentai.org/g/12/abc"),
            None,
            true,
            1
        )
    );
}

#[test]
fn the_profile_and_user_config_pages() {
    assert_eq!(
        shape(&plan(&with_url(
            ExchangeKind::Profile,
            "https://forums.e-hentai.org/p"
        ))),
        (
            Method::Get,
            "https://forums.e-hentai.org/p",
            Some("https://forums.e-hentai.org/"),
            None,
            true,
            1
        )
    );
    assert_eq!(
        shape(&plan(&request(
            ExchangeKind::UserConfig,
            GallerySite::Public
        ))),
        (
            Method::Get,
            "https://e-hentai.org/uconfig.php",
            None,
            None,
            true,
            1
        )
    );
    assert_eq!(
        shape(&plan(&request(
            ExchangeKind::UserConfig,
            GallerySite::ExHentai
        ))),
        (
            Method::Get,
            "https://exhentai.org/uconfig.php",
            None,
            None,
            true,
            2
        )
    );
}

#[test]
fn sign_in_marks_the_credentials_for_android() {
    let plan = plan(&request(ExchangeKind::SignIn, GallerySite::ExHentai));
    assert_eq!(
        shape(&plan),
        (
            Method::Post,
            "https://forums.e-hentai.org/index.php?act=Login&CODE=01",
            Some("https://forums.e-hentai.org/index.php?act=Login&CODE=00"),
            Some("https://forums.e-hentai.org"),
            true,
            1
        )
    );
    let field = |name: &str, value: &str| ExchangeField {
        name: name.to_owned(),
        value: value.to_owned(),
        credential: None,
    };
    let credential = |name: &str, credential| ExchangeField {
        name: name.to_owned(),
        value: String::new(),
        credential: Some(credential),
    };
    assert_eq!(
        plan.form,
        vec![
            field(
                "referer",
                "https://forums.e-hentai.org/index.php?act=Login&CODE=00"
            ),
            field("b", ""),
            field("bt", ""),
            credential("UserName", Credential::Username),
            credential("PassWord", Credential::Password),
            field("CookieDate", "1"),
        ]
    );
}

#[test]
fn resetting_the_quota_posts_to_home() {
    let plan = plan(&request(
        ExchangeKind::ResetImageLimits,
        GallerySite::ExHentai,
    ));
    assert_eq!(
        shape(&plan),
        (
            Method::Post,
            "https://e-hentai.org/home.php",
            None,
            None,
            true,
            1
        )
    );
    assert_eq!(
        plan.form,
        vec![ExchangeField {
            name: "reset_imagelimit".to_owned(),
            value: "Reset Quota".to_owned(),
            credential: None,
        }]
    );
}

#[test]
fn original_images_and_comment_results() {
    let image = ExchangeRequest {
        referer: Some("https://e-hentai.org/s/a/1-1".to_owned()),
        ..with_url(
            ExchangeKind::OriginalImage,
            "https://e-hentai.org/fullimg/1",
        )
    };
    assert_eq!(
        shape(&plan(&image)),
        (
            Method::Get,
            "https://e-hentai.org/fullimg/1",
            Some("https://e-hentai.org/s/a/1-1"),
            None,
            false,
            1
        )
    );
    assert_eq!(
        plan(&with_url(
            ExchangeKind::OriginalImage,
            "https://e-hentai.org/fullimg/1"
        ))
        .referer,
        None
    );
    let posted = "https://e-hentai.org/g/12/abc/";
    assert_eq!(
        shape(&plan(&with_url(ExchangeKind::CommentResult, posted))),
        (Method::Get, posted, Some(posted), None, true, 1)
    );
    let moved = ExchangeRequest {
        location: Some("https://e-hentai.org/g/12/abc/?hc=1".to_owned()),
        ..with_url(ExchangeKind::CommentResult, posted)
    };
    assert_eq!(
        shape(&plan(&moved)),
        (
            Method::Get,
            "https://e-hentai.org/g/12/abc/?hc=1",
            Some(posted),
            None,
            true,
            1
        )
    );
}

#[test]
fn invalid_requests_are_refused() {
    let mut requests = vec![ExchangeRequest {
        version: 2,
        ..request(ExchangeKind::Home, GallerySite::Public)
    }];
    for kind in [
        ExchangeKind::OriginalImage,
        ExchangeKind::Profile,
        ExchangeKind::GalleryPage,
        ExchangeKind::GalleryList,
        ExchangeKind::GalleryDetail,
        ExchangeKind::Previews,
        ExchangeKind::Favorites,
        ExchangeKind::CommentResult,
    ] {
        requests.push(request(kind, GallerySite::Public));
    }
    for request in requests {
        let envelope = build_envelope(&request);
        assert_eq!(envelope.payload, None);
        assert_eq!(
            envelope.error,
            Some(RustError::Error("Invalid exchange request".to_owned()))
        );
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin tests send, by name. The Kotlin fake native call
/// answers each with this table's response, so both sides encode alike.
fn wire_cases() -> Vec<(&'static str, ExchangeRequest)> {
    let public = GallerySite::Public;
    let ex = GallerySite::ExHentai;
    let site = |site, request: ExchangeRequest| ExchangeRequest { site, ..request };
    vec![
        (
            "originalImage",
            ExchangeRequest {
                referer: Some("https://e-hentai.org/s/abc/12-1".to_owned()),
                ..with_url(
                    ExchangeKind::OriginalImage,
                    "https://e-hentai.org/fullimg/12/1/x/a.jpg",
                )
            },
        ),
        (
            "multiPageViewer",
            gallery(ExchangeKind::MultiPageViewer, public),
        ),
        (
            "multiPageViewerEx",
            gallery(ExchangeKind::MultiPageViewer, ex),
        ),
        ("torrentList", gallery(ExchangeKind::TorrentList, public)),
        ("home", request(ExchangeKind::Home, public)),
        ("funds", request(ExchangeKind::Funds, public)),
        ("news", request(ExchangeKind::News, public)),
        ("forums", request(ExchangeKind::Forums, public)),
        (
            "profile",
            with_url(
                ExchangeKind::Profile,
                "https://forums.e-hentai.org/index.php?showuser=1",
            ),
        ),
        ("userConfig", request(ExchangeKind::UserConfig, public)),
        ("userConfigEx", request(ExchangeKind::UserConfig, ex)),
        (
            "galleryPage",
            ExchangeRequest {
                url: Some("https://e-hentai.org/s/def/12-1".to_owned()),
                ..gallery(ExchangeKind::GalleryPage, public)
            },
        ),
        (
            "galleryList",
            with_url(
                ExchangeKind::GalleryList,
                "https://e-hentai.org/?f_search=a+b",
            ),
        ),
        (
            "galleryListEx",
            site(
                ex,
                with_url(ExchangeKind::GalleryList, "https://exhentai.org/"),
            ),
        ),
        (
            "galleryDetail",
            with_url(
                ExchangeKind::GalleryDetail,
                "https://e-hentai.org/g/12/abc/",
            ),
        ),
        (
            "previews",
            with_url(ExchangeKind::Previews, "https://e-hentai.org/g/12/abc/?p=1"),
        ),
        (
            "favorites",
            with_url(
                ExchangeKind::Favorites,
                "https://e-hentai.org/favorites.php",
            ),
        ),
        ("favoriteNote", gallery(ExchangeKind::FavoriteNote, public)),
        ("signIn", request(ExchangeKind::SignIn, public)),
        (
            "resetImageLimits",
            request(ExchangeKind::ResetImageLimits, public),
        ),
        (
            "commentResult",
            with_url(
                ExchangeKind::CommentResult,
                "https://e-hentai.org/g/12/abc/",
            ),
        ),
        (
            "commentResultMoved",
            ExchangeRequest {
                location: Some("https://e-hentai.org/g/12/abc/?hc=1".to_owned()),
                ..with_url(
                    ExchangeKind::CommentResult,
                    "https://e-hentai.org/g/12/abc/",
                )
            },
        ),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<ExchangeRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../test_data/exchange_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
