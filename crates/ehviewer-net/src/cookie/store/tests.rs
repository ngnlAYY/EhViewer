use super::{
    CLEAR_IGNEOUS, CookieStoreKind, CookieStorePlan, CookieStoreRequest, CookieWrites, SiteCookies,
    build_envelope, capture_writes, request_header, response_writes, site_cookies,
};
use crate::cookie::{Cookie, CookieError, CookieErrorKind, server};
use ehviewer_domain::contracts::{ApiEnvelope, RustError};
use std::fmt::Write as _;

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
fn site_reads_follow_ehcookiestore() {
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
fn clearing_igneous_is_ktors_rendering() {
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

fn request(kind: CookieStoreKind) -> CookieStoreRequest {
    CookieStoreRequest {
        version: 1,
        kind,
        host: None,
        cookies: None,
        headers: None,
    }
}

fn plan(request: &CookieStoreRequest) -> CookieStorePlan {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "cookieStore")
    );
    envelope.payload.expect("a plan")
}

#[test]
fn every_operation_runs_through_the_envelope() {
    let empty = |kind| CookieStorePlan {
        kind,
        header: None,
        writes: Vec::new(),
        failure: None,
        site: None,
    };
    assert_eq!(
        plan(&CookieStoreRequest {
            host: Some("e-hentai.org".to_owned()),
            ..request(CookieStoreKind::Request)
        }),
        CookieStorePlan {
            header: Some("nw=1".to_owned()),
            ..empty(CookieStoreKind::Request)
        }
    );
    assert_eq!(
        plan(&CookieStoreRequest {
            headers: Some(strings(&["a=b; Max-Age=x"])),
            ..request(CookieStoreKind::Response)
        }),
        CookieStorePlan {
            failure: Some(CookieError::new(
                CookieErrorKind::NumberFormat,
                "For input string: \"x\""
            )),
            ..empty(CookieStoreKind::Response)
        }
    );
    assert_eq!(
        plan(&CookieStoreRequest {
            cookies: Some("a=1".to_owned()),
            ..request(CookieStoreKind::Capture)
        }),
        CookieStorePlan {
            writes: strings(&["a=1; $x-enc=RAW"]),
            ..empty(CookieStoreKind::Capture)
        }
    );
    assert_eq!(
        plan(&request(CookieStoreKind::Site)),
        CookieStorePlan {
            site: Some(SiteCookies::default()),
            ..empty(CookieStoreKind::Site)
        }
    );
    assert_eq!(
        plan(&request(CookieStoreKind::ClearIgneous)),
        CookieStorePlan {
            writes: strings(&[CLEAR_IGNEOUS]),
            ..empty(CookieStoreKind::ClearIgneous)
        }
    );
}

#[test]
fn invalid_requests_are_refused() {
    for request in [
        CookieStoreRequest {
            version: 2,
            ..request(CookieStoreKind::ClearIgneous)
        },
        request(CookieStoreKind::Request),
        request(CookieStoreKind::Response),
        request(CookieStoreKind::Capture),
    ] {
        let envelope = build_envelope(&request);
        assert_eq!(envelope.payload, None);
        assert_eq!(
            envelope.error,
            Some(RustError::Error("Invalid cookie store request".to_owned()))
        );
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

#[test]
fn the_wire_matches_the_kotlin_goldens() {
    let request = CookieStoreRequest {
        headers: Some(strings(&["a=1", "\u{1c}b=2"])),
        ..request(CookieStoreKind::Response)
    };
    let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
    assert_eq!(hex(&request_cbor), REQUEST_GOLDEN_CBOR_HEX);
    assert_eq!(
        serde_cbor::from_slice::<CookieStoreRequest>(&request_cbor).expect("decodes"),
        request
    );
    let response: ApiEnvelope<CookieStorePlan> = build_envelope(&request);
    assert_eq!(
        hex(&serde_cbor::to_vec(&response).expect("encodes")),
        RESPONSE_GOLDEN_CBOR_HEX
    );
    let site_request = CookieStoreRequest {
        cookies: Some(MEMBER.to_owned()),
        ..super::tests::request(CookieStoreKind::Site)
    };
    assert_eq!(
        hex(&serde_cbor::to_vec(&site_request).expect("encodes")),
        SITE_REQUEST_GOLDEN_CBOR_HEX
    );
    let site = build_envelope(&site_request);
    assert_eq!(
        hex(&serde_cbor::to_vec(&site).expect("encodes")),
        SITE_GOLDEN_CBOR_HEX
    );
}

const REQUEST_GOLDEN_CBOR_HEX: &str =
    "a36776657273696f6e01646b696e6468726573706f6e736567686561646572738263613d31641c623d32";
const RESPONSE_GOLDEN_CBOR_HEX: &str = "a46776657273696f6e01666d6f64756c656b636f6f6b696553746f7265677061796c6f6164a5646b696e6468726573706f6e736566686561646572f666777269746573816f613d313b2024782d656e633d524157676661696c757265a2646b696e646f696c6c6567616c417267756d656e74676d657373616765781c436f6f6b6965206e616d65206973206e6f742076616c69643a201c626473697465f6656572726f72f6";
const SITE_REQUEST_GOLDEN_CBOR_HEX: &str = "a36776657273696f6e01646b696e64647369746567636f6f6b69657378686970625f6d656d6265725f69643d313233343536373b206970625f706173735f686173683d30313233616263643b2069676e656f75733d666564633b20686174685f7065726b733d6d312e6d322d6135623663373b2063665f636c656172616e63653d782e792d7a";
const SITE_GOLDEN_CBOR_HEX: &str = "a46776657273696f6e01666d6f64756c656b636f6f6b696553746f7265677061796c6f6164a5646b696e64647369746566686561646572f66677726974657380676661696c757265f66473697465a6687369676e6564496ef5686d656d626572496467313233343536376870617373486173686830313233616263646769676e656f7573646665646369686174685065726b73656d312e6d3272636c6f7564666c6172654279706173736564f5656572726f72f6";
