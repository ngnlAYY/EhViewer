use std::sync::Arc;

use ehviewer_domain::session::GallerySite;
use ehviewer_http::{Config, Headers, MemoryJar, Response};
use url::Url;

use super::*;

fn engine() -> Engine {
    Engine::new(Config::new("141.0.1"), Arc::new(MemoryJar::new())).unwrap()
}

fn response(host: &str, status: u16, body: &str) -> Response {
    Response::new(
        status,
        Url::parse(&format!("https://{host}/x")).unwrap(),
        Headers::default(),
        body.as_bytes().to_vec(),
    )
}

#[test]
fn a_failure_of_a_good_response_is_reported() {
    let error = engine().classify(
        &response("e-hentai.org", 200, "page"),
        Rejection::Failure(Failure::NoHits),
    );
    assert!(
        matches!(error, Error::Failure(Failure::NoHits)),
        "{error:?}"
    );
}

#[test]
fn a_bad_status_hides_a_failure_except_an_unavailable_gallery() {
    let other = engine().classify(
        &response("e-hentai.org", 503, "page"),
        Rejection::Failure(Failure::NoHits),
    );
    assert!(matches!(other, Error::HttpStatus(503)), "{other:?}");
    let gone = engine().classify(
        &response("e-hentai.org", 404, "page"),
        Rejection::Failure(Failure::GalleryUnavailable("removed".into())),
    );
    assert!(
        matches!(gone, Error::Failure(Failure::GalleryUnavailable(reason)) if reason == "removed")
    );
}

#[test]
fn an_empty_response_is_an_ip_ban_by_site() {
    for (host, site) in [
        ("exhentai.org", GallerySite::ExHentai),
        ("e-hentai.org", GallerySite::Public),
        ("api.e-hentai.org", GallerySite::Public),
    ] {
        let error = engine().classify(&response(host, 200, ""), Rejection::Unparsed(String::new()));
        assert!(
            matches!(error, Error::EmptyResponse(found) if found == site),
            "{host}: {error:?}"
        );
    }
}

#[test]
fn an_unparsed_good_response_is_a_parse_failure() {
    let error = engine().classify(
        &response("e-hentai.org", 200, "page"),
        Rejection::Unparsed(String::new()),
    );
    assert!(matches!(error, Error::ParseFailure), "{error:?}");
}

#[test]
fn a_rethrown_error_survives_a_good_response() {
    let error = engine().classify(
        &response("e-hentai.org", 302, "page"),
        Rejection::Rethrow(Error::InsufficientGp),
    );
    assert!(matches!(error, Error::HttpStatus(302)), "{error:?}");
    let error = engine().classify(
        &response("e-hentai.org", 200, "page"),
        Rejection::Rethrow(Error::InsufficientGp),
    );
    assert!(matches!(error, Error::InsufficientGp), "{error:?}");
}

#[test]
fn parser_errors_become_business_failures() {
    use ehviewer_net::Error as Net;
    use ehviewer_net::gallery::Error as Gallery;
    let failure = |rejection: Rejection| match rejection {
        Rejection::Failure(failure) => failure,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        failure(Net::Failed("m".into()).into()),
        Failure::Other("m".into())
    );
    assert_eq!(failure(Net::NeedLogin.into()), Failure::NeedLogin);
    assert_eq!(
        failure(Net::IpBanned("d".into()).into()),
        Failure::IpBanned("d".into())
    );
    assert_eq!(
        failure(Net::InsufficientFunds.into()),
        Failure::InsufficientFunds
    );
    let cases = [
        (Gallery::NoHits, Failure::NoHits),
        (Gallery::NoWatched, Failure::NoWatched),
        (Gallery::NoHathClient, Failure::NoHathClient),
        (Gallery::InsufficientFunds, Failure::InsufficientFunds),
        (
            Gallery::GalleryUnavailable("r".into()),
            Failure::GalleryUnavailable("r".into()),
        ),
        (Gallery::IpBanned("d".into()), Failure::IpBanned("d".into())),
        (Gallery::Invalid("m".into()), Failure::Other("m".into())),
    ];
    for (error, expected) in cases {
        assert_eq!(failure(error.into()), expected);
    }
}
