use std::error::Error as _;

use super::*;

#[test]
fn http_errors_map_to_the_engine_errors_that_name_them() {
    assert!(matches!(
        Error::from(ehviewer_http::Error::NotLoggedIn),
        Error::Failure(Failure::NeedLogin)
    ));
    assert!(matches!(
        Error::from(ehviewer_http::Error::InsufficientGp),
        Error::InsufficientGp
    ));
    assert!(matches!(
        Error::from(ehviewer_http::Error::Timeout),
        Error::Http(ehviewer_http::Error::Timeout)
    ));
    assert!(matches!(
        Error::from(Failure::NoHits),
        Error::Failure(Failure::NoHits)
    ));
}

#[test]
fn net_errors_map_to_business_failures() {
    assert!(matches!(
        Error::from(ehviewer_net::Error::NoHits),
        Error::Failure(Failure::NoHits)
    ));
    assert!(matches!(
        Error::from(ehviewer_net::Error::Invalid("m".into())),
        Error::Failure(Failure::Other(message)) if message == "m"
    ));
}

#[test]
fn every_error_has_a_text_without_data() {
    let cases = [
        (Error::Http(ehviewer_http::Error::Timeout), "timeout"),
        (Error::Failure(Failure::NeedLogin), "sign-in required"),
        (Error::InsufficientGp, "insufficient GP"),
        (Error::CloudflareChallenge, "Cloudflare challenge"),
        (Error::EmptyResponse(GallerySite::ExHentai), SAD_PANDA),
        (Error::EmptyResponse(GallerySite::Public), "IP banned"),
        (Error::HttpStatus(503), "HTTP status 503"),
        (Error::ParseFailure, "Parse error"),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text);
    }
}

#[test]
fn the_catalog_texts_have_keys() {
    assert_eq!(
        Error::EmptyResponse(GallerySite::Public).key(),
        Some(Str::ErrorIpBanned)
    );
    assert_eq!(Error::ParseFailure.key(), Some(Str::ErrorParseError));
    assert_eq!(
        Error::Http(ehviewer_http::Error::Timeout).key(),
        Some(Str::ErrorTimeout)
    );
    assert_eq!(Error::InsufficientGp.key(), Some(Str::InsufficientGp));
    assert_eq!(
        Error::Failure(Failure::NoHathClient).key(),
        Some(Str::DownloadArchiveFailureNoHath)
    );
    assert_eq!(
        Error::Failure(Failure::InsufficientFunds).key(),
        Some(Str::InsufficientFunds)
    );
    assert_eq!(Error::Failure(Failure::NoHits).key(), None);
    assert_eq!(
        Error::CloudflareChallenge.key(),
        Some(Str::CloudflareBypassFailed)
    );
    assert_eq!(Error::EmptyResponse(GallerySite::ExHentai).key(), None);
    assert_eq!(Error::HttpStatus(503).key(), None);
}

#[test]
fn wrapped_errors_are_the_source() {
    assert!(
        Error::Http(ehviewer_http::Error::Timeout)
            .source()
            .is_some()
    );
    assert!(Error::Failure(Failure::NoHits).source().is_some());
    assert!(Error::ParseFailure.source().is_none());
}
