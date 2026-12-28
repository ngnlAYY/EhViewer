use std::io;

use ehviewer_domain::session::{Failure as SiteFailure, GallerySite};
use ehviewer_engine::Error as EngineError;
use ehviewer_http::Error as HttpError;

use super::{Error, Failure, Fatal, PageError};

#[test]
fn only_the_failures_that_need_the_user_are_fatal() {
    assert_eq!(Failure::Quota.fatal(), Some(Fatal::QuotaExceeded));
    assert_eq!(
        Failure::Engine(EngineError::InsufficientGp).fatal(),
        Some(Fatal::InsufficientGp)
    );
    assert_eq!(
        Failure::Engine(EngineError::Failure(SiteFailure::IpBanned(
            "banned".to_owned()
        )))
        .fatal(),
        Some(Fatal::IpBanned("banned".to_owned()))
    );
    assert_eq!(
        Failure::Engine(EngineError::EmptyResponse(GallerySite::Public)).fatal(),
        Some(Fatal::IpBanned("IP banned".to_owned()))
    );
    assert_eq!(Failure::Engine(EngineError::ParseFailure).fatal(), None);
    assert_eq!(Failure::LowSpeed.fatal(), None);
}

#[test]
fn fatal_failures_show_the_fatal_message() {
    assert_eq!(Failure::Quota.message(), "Image quota exhausted");
    assert_eq!(
        Failure::Engine(EngineError::InsufficientGp).message(),
        "Insufficient GP to download original images"
    );
    assert_eq!(
        Failure::Engine(EngineError::Failure(SiteFailure::IpBanned(
            "banned".to_owned()
        )))
        .message(),
        "banned"
    );
}

#[test]
fn only_the_ban_of_an_empty_response_has_a_catalog_text() {
    use ehviewer_i18n::Str;

    assert_eq!(
        Fatal::IpBanned("IP banned".to_owned()).key(),
        Some(Str::ErrorIpBanned)
    );
    assert_eq!(Fatal::IpBanned("banned until".to_owned()).key(), None);
}

#[test]
fn timeouts_show_one_message() {
    for failure in [
        Failure::ConnectTimeout,
        Failure::LowSpeed,
        Failure::Http(HttpError::Timeout),
        Failure::Engine(EngineError::Http(HttpError::Timeout)),
    ] {
        assert_eq!(failure.message(), "Timeout");
    }
}

#[test]
fn page_errors_carry_the_catalog_key_of_their_text() {
    use ehviewer_i18n::Str;

    let timeout = Failure::LowSpeed.page_error();
    assert_eq!(timeout.key(), Some(Str::ErrorTimeout));
    assert_eq!(timeout.text(), "Timeout");
    assert_eq!(timeout.to_string(), "Timeout");
    let banned = Failure::Engine(EngineError::EmptyResponse(GallerySite::Public)).page_error();
    assert_eq!(banned.key(), Some(Str::ErrorIpBanned));
    assert_eq!(banned.text(), "IP banned");
    let parse = Failure::Engine(EngineError::ParseFailure).page_error();
    assert_eq!(parse.key(), Some(Str::ErrorParseError));
    let panda = Failure::Engine(EngineError::EmptyResponse(GallerySite::ExHentai)).page_error();
    assert_eq!(panda.key(), None);
    assert_eq!(Failure::Status(503).page_error().key(), None);
    assert_eq!(Failure::Quota.page_error().key(), Some(Str::Error509));
    let funds = Failure::Engine(EngineError::InsufficientGp).page_error();
    assert_eq!(funds.key(), Some(Str::InsufficientGp));
    assert_eq!(funds.text(), "Insufficient GP to download original images");
    assert_eq!(
        PageError::keyed(Str::ErrorGetPtokenError).text(),
        "Get pToken error"
    );
    assert_eq!(PageError::plain("x".to_owned()).key(), None);
    for refused in [
        Failure::Http(HttpError::Certificate),
        Failure::Engine(EngineError::Http(HttpError::Certificate)),
    ] {
        assert_eq!(
            refused.page_error(),
            PageError::keyed(Str::ErrorCertificateRefused)
        );
    }
}

#[test]
fn other_failures_show_their_own_message() {
    assert_eq!(
        Failure::Engine(EngineError::HttpStatus(503)).message(),
        "503 Service Unavailable"
    );
    assert_eq!(
        Failure::Http(HttpError::InvalidUrl).message(),
        "invalid URL"
    );
    assert_eq!(Failure::Status(404).message(), "404 Not Found");
    assert_eq!(Failure::Status(599).message(), "599");
    assert_eq!(Failure::NotSaved.message(), "Check failed.");
    assert_eq!(Failure::Xml.message(), "invalid ComicInfo XML");
    assert_eq!(Failure::Cancelled.message(), "Cancelled");
    assert_eq!(
        Failure::Storage(io::Error::other("disk full")).message(),
        "disk full"
    );
    assert_eq!(
        Failure::Hash {
            expected: "aa".to_owned(),
            actual: "bb".to_owned(),
            url: "http://x/h/aa".to_owned(),
        }
        .message(),
        "File hash mismatch: expected aa, but got bb\nURL: http://x/h/aa"
    );
}

#[test]
fn a_missing_file_is_told_from_other_storage_failures() {
    assert!(Failure::Storage(io::Error::from(io::ErrorKind::NotFound)).is_not_found());
    assert!(!Failure::Storage(io::Error::other("x")).is_not_found());
    assert!(!Failure::LowSpeed.is_not_found());
}

#[test]
fn errors_describe_themselves() {
    use std::error::Error as _;
    let errors = [
        (Error::NoPages, "the gallery has no usable page count"),
        (Error::NotReady, "the page count is not resolved yet"),
        (
            Error::PageOutOfRange { index: 5, pages: 3 },
            "page 5 is outside the 3 pages",
        ),
        (
            Error::DownloadHeld,
            "the gallery already has a download reference",
        ),
        (Error::NotHeld, "the reference is not held"),
        (Error::Storage(io::Error::other("bad")), "storage: bad"),
    ];
    for (error, text) in errors {
        assert_eq!(error.to_string(), text);
    }
    assert!(Error::Storage(io::Error::other("bad")).source().is_some());
    assert!(Error::NoPages.source().is_none());
}
