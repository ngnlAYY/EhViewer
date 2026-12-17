use super::*;

const PUBLIC: GallerySite = GallerySite::Public;
const EX: GallerySite = GallerySite::ExHentai;

/// Method, URL, `Referer`, `Origin`, redirects and attempts.
fn shape(plan: &Plan) -> (Method, &str, Option<&str>, Option<&str>, bool, u8) {
    (
        plan.method,
        plan.url.as_str(),
        plan.referer.as_deref(),
        plan.origin.as_deref(),
        plan.follow_redirects,
        plan.attempts,
    )
}

fn url_exchange(make: fn(String) -> Exchange, url: &str) -> Exchange {
    make(url.to_owned())
}

#[test]
fn fixed_pages_are_the_site_constants() {
    for site in [PUBLIC, EX] {
        for (exchange, url, referer) in [
            (Exchange::Home, "https://e-hentai.org/home.php", None),
            (
                Exchange::Funds,
                "https://e-hentai.org/exchange.php?t=gp",
                None,
            ),
            (
                Exchange::News,
                "https://e-hentai.org/news.php",
                Some("https://e-hentai.org"),
            ),
            (Exchange::Forums, "https://forums.e-hentai.org/", None),
        ] {
            let plan = exchange.plan(site);
            assert_eq!(shape(&plan), (Method::Get, url, referer, None, true, 1));
            assert_eq!(plan.form, [] as [_; 0]);
        }
    }
}

#[test]
fn pages_read_by_url_send_the_site_referer() {
    for (site, origin) in [
        (PUBLIC, "https://e-hentai.org"),
        (EX, "https://exhentai.org"),
    ] {
        for make in [
            (|url| Exchange::GalleryList { url }) as fn(String) -> Exchange,
            |url| Exchange::GalleryDetail { url },
            |url| Exchange::Previews { url },
            |url| Exchange::Favorites { url },
        ] {
            let plan = url_exchange(make, "https://x.test/a?b=c d").plan(site);
            assert_eq!(
                shape(&plan),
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
    let gid = 12;
    let token = || "abc".to_owned();
    assert_eq!(
        shape(
            &Exchange::MultiPageViewer {
                gid,
                token: token()
            }
            .plan(EX)
        ),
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
        shape(
            &Exchange::TorrentList {
                gid,
                token: token()
            }
            .plan(PUBLIC)
        ),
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
        shape(
            &Exchange::FavoriteNote {
                gid,
                token: token()
            }
            .plan(EX)
        ),
        (
            Method::Get,
            "https://exhentai.org/gallerypopups.php?gid=12&t=abc&act=addfav",
            Some("https://exhentai.org/g/12/abc"),
            None,
            true,
            1
        )
    );
    let page = Exchange::GalleryPage {
        url: "https://e-hentai.org/s/def/12-1".to_owned(),
        gid,
        token: token(),
    };
    assert_eq!(
        shape(&page.plan(PUBLIC)),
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
        shape(
            &Exchange::Profile {
                url: "https://forums.e-hentai.org/p".to_owned()
            }
            .plan(PUBLIC)
        ),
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
        shape(&Exchange::UserConfig.plan(PUBLIC)),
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
        shape(&Exchange::UserConfig.plan(EX)),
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
fn sign_in_marks_the_credentials_for_the_transport() {
    let plan = Exchange::SignIn.plan(EX);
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
    assert_eq!(
        plan.form,
        vec![
            Field::text(
                "referer",
                "https://forums.e-hentai.org/index.php?act=Login&CODE=00"
            ),
            Field::text("b", ""),
            Field::text("bt", ""),
            Field::new("UserName", FieldValue::Username),
            Field::new("PassWord", FieldValue::Password),
            Field::text("CookieDate", "1"),
        ]
    );
}

#[test]
fn resetting_the_quota_posts_to_home() {
    let plan = Exchange::ResetImageLimits.plan(EX);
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
        vec![Field::text("reset_imagelimit", "Reset Quota")]
    );
}

#[test]
fn original_images_do_not_follow_redirects() {
    let image = Exchange::OriginalImage {
        url: "https://e-hentai.org/fullimg/1".to_owned(),
        referer: Some("https://e-hentai.org/s/a/1-1".to_owned()),
    };
    assert_eq!(
        shape(&image.plan(PUBLIC)),
        (
            Method::Get,
            "https://e-hentai.org/fullimg/1",
            Some("https://e-hentai.org/s/a/1-1"),
            None,
            false,
            1
        )
    );
    let bare = Exchange::OriginalImage {
        url: "https://e-hentai.org/fullimg/1".to_owned(),
        referer: None,
    };
    assert_eq!(bare.plan(PUBLIC).referer, None);
}

#[test]
fn comment_results_follow_the_location_or_the_posted_url() {
    let posted = "https://e-hentai.org/g/12/abc/";
    let stayed = Exchange::CommentResult {
        url: posted.to_owned(),
        location: None,
    };
    assert_eq!(
        shape(&stayed.plan(PUBLIC)),
        (Method::Get, posted, Some(posted), None, true, 1)
    );
    let moved = Exchange::CommentResult {
        url: posted.to_owned(),
        location: Some("https://e-hentai.org/g/12/abc/?hc=1".to_owned()),
    };
    assert_eq!(
        shape(&moved.plan(PUBLIC)),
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
