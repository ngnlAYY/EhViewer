use std::io;

use super::*;

#[test]
fn only_an_http_status_has_a_status() {
    assert_eq!(Error::Status(404).status(), Some(404));
    assert_eq!(Error::Empty.status(), None);
}

#[test]
fn only_a_missing_avatar_refreshes_the_profile() {
    assert!(Error::Status(404).refreshes_profile());
    assert!(!Error::Status(500).refreshes_profile());
    assert!(!Error::Empty.refreshes_profile());
}

#[test]
fn messages_state_what_failed() {
    let cases = [
        (Error::Http(ehviewer_http::Error::Timeout), "timeout"),
        (Error::Status(503), "HTTP status 503"),
        (Error::Empty, "the response has no body"),
        (Error::TooLarge { limit: 9 }, "the response exceeds 9 bytes"),
        (Error::Storage(io::Error::other("full")), "storage: full"),
        (
            Error::Decode(decode::Error::Unsupported),
            "unsupported image format",
        ),
        (Error::NoExtension, "the thumbnail key has no extension"),
        (Error::Task, "the task did not finish"),
    ];
    for (error, message) in cases {
        assert_eq!(error.to_string(), message);
    }
}

#[test]
fn a_failed_request_shows_the_failed_image() {
    let failed = Failed::new(Error::Empty);
    assert_eq!(failed.image, ErrorImage::ImageFailed);
    assert_eq!(failed.to_string(), "the response has no body");
}

#[test]
fn errors_convert_from_their_sources() {
    assert!(matches!(
        Error::from(ehviewer_http::Error::Timeout),
        Error::Http(_)
    ));
    assert!(matches!(
        Error::from(decode::Error::OutOfMemory),
        Error::Decode(_)
    ));
}
