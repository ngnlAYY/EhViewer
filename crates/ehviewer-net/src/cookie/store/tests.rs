use super::{
    CLEAR_IGNEOUS, CookieWrites, SiteCookies, capture_writes, request_header, response_writes,
    site_cookies,
};
use crate::cookie::{Cookie, CookieError, CookieErrorKind, server};

const MEMBER: &str = "ipb_member_id=1234567; ipb_pass_hash=0123abcd; igneous=fedc; hath_perks=m1.m2-a5b6c7; cf_clearance=x.y-z";

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

#[test]
fn requests_send_the_stored_cookies_and_the_content_warning_skip() {
    assert_eq!(
        request_header("e-hentai.org", Some("ipb_member_id=1; ipb_pass_hash=ab")).as_deref(),
        Some("ipb_member_id=1; ipb_pass_hash=ab; nw=1")
    );
    assert_eq!(
        request_header("exhentai.org", Some("igneous=x; sk=y")).as_deref(),
        Some("igneous=x; sk=y")
    );
    assert_eq!(
        request_header("e-hentai.org", None).as_deref(),
        Some("nw=1")
    );
    assert_eq!(
        request_header("e-hentai.org", Some("nw=1")).as_deref(),
        Some("nw=1; nw=1")
    );
    assert_eq!(request_header("exhentai.org", None), None);
    assert_eq!(request_header("exhentai.org", Some("")), None);
    assert_eq!(request_header("api.e-hentai.org", Some("$Version=1")), None);
    assert_eq!(
        request_header("exhentai.org", Some("a=x y; b=%41; c=\"q\"; d")).as_deref(),
        Some("a=x+y; b=%2541; c=q; d=")
    );
}

#[test]
fn responses_write_every_cookie_but_utmp() {
    let writes = response_writes(&strings(&[
        "ipb_member_id=1234567; Max-Age=31536000; Domain=.e-hentai.org; Path=/",
        "__utmp=x; Path=/",
        "a=b, c=d; Expires=Wed, 21 Oct 2015 07:28:00 GMT",
    ]));
    assert_eq!(
        writes,
        CookieWrites {
            headers: strings(&[
                "ipb_member_id=1234567; Max-Age=31536000; Domain=.e-hentai.org; Path=/; $x-enc=RAW",
                "a=b; $x-enc=RAW",
                "c=d; Expires=Wed, 21 Oct 2015 07:28:00 GMT; $x-enc=RAW",
            ]),
            failure: None,
        }
    );
    assert_eq!(response_writes(&[]), CookieWrites::default());
}

#[test]
fn a_parse_failure_writes_nothing_and_a_render_failure_keeps_earlier_writes() {
    assert_eq!(
        response_writes(&strings(&["a=1", "a=b; Max-Age=x"])),
        CookieWrites {
            headers: Vec::new(),
            failure: Some(CookieError::new(
                CookieErrorKind::NumberFormat,
                "For input string: \"x\""
            )),
        }
    );
    assert_eq!(
        response_writes(&strings(&["a=1", "\u{1c}b=2", "c=3"])),
        CookieWrites {
            headers: strings(&["a=1; $x-enc=RAW"]),
            failure: Some(CookieError::new(
                CookieErrorKind::IllegalArgument,
                "Cookie name is not valid: \u{1c}b"
            )),
        }
    );
}

#[test]
fn captured_request_cookies_are_stored_raw() {
    assert_eq!(
        capture_writes("a=1; __utmp=2; b=x y; $Path=/"),
        CookieWrites {
            headers: strings(&["a=1; $x-enc=RAW", "b=x y; $x-enc=RAW"]),
            failure: None,
        }
    );
    assert_eq!(
        capture_writes("\u{1f}a=1")
            .failure
            .map(|failure| failure.kind),
        Some(CookieErrorKind::IllegalArgument)
    );
}

#[test]
fn site_reads_follow_the_cookie_names() {
    assert_eq!(
        site_cookies(Some(MEMBER)),
        SiteCookies {
            signed_in: true,
            member_id: Some("1234567".to_owned()),
            pass_hash: Some("0123abcd".to_owned()),
            igneous: Some("fedc".to_owned()),
            hath_perks: Some("m1.m2".to_owned()),
            cloudflare_bypassed: true,
        }
    );
    assert_eq!(site_cookies(None), SiteCookies::default());
    let partial = site_cookies(Some("ipb_member_id=1; hath_perks=q"));
    assert!(!partial.signed_in);
    assert_eq!(partial.hath_perks.as_deref(), Some("q"));
    assert!(!site_cookies(Some("ipb_pass_hash=1; cf_clearance")).signed_in);
    assert!(site_cookies(Some("cf_clearance")).cloudflare_bypassed);
}

#[test]
fn clearing_igneous_is_the_rendered_expired_cookie() {
    let cookie = Cookie {
        max_age: Some(0),
        domain: Some("exhentai.org".to_owned()),
        path: Some("/".to_owned()),
        ..Cookie::new("igneous", "")
    };
    assert_eq!(
        server::render_set_cookie_header(&cookie).as_deref(),
        Ok(CLEAR_IGNEOUS)
    );
}

#[test]
fn the_multi_page_viewer_needs_the_q_perk() {
    assert!(site_cookies(Some("hath_perks=m1.q-a5")).mpv_available());
    assert!(!site_cookies(Some("hath_perks=m1.m2-q")).mpv_available());
    assert!(!site_cookies(Some("ipb_member_id=1")).mpv_available());
    assert!(!site_cookies(None).mpv_available());
}
