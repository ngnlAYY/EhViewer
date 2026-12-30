use super::*;
use crate::headers::Headers;

fn response() -> Response {
    Response::new(
        302,
        "http://127.0.0.1/".parse().unwrap(),
        Headers::default(),
        Vec::new(),
    )
}

#[test]
fn every_error_has_a_text_without_data() {
    let cases = [
        (Error::Client("tls".to_owned()), "HTTP client: tls"),
        (Error::InvalidUrl, "invalid URL"),
        (Error::InvalidHeader, "invalid header"),
        (Error::MissingCredentials, "the form needs credentials"),
        (Error::Timeout, "timeout"),
        (Error::Certificate, "the server's certificate was refused"),
        (Error::Connect("refused".to_owned()), "connect: refused"),
        (Error::Transfer("reset".to_owned()), "transfer: reset"),
        (Error::TooManyRedirects, "too many redirects"),
        (
            Error::BodyTooLarge { limit: 5 },
            "response body exceeds 5 bytes",
        ),
        (Error::NotLoggedIn, "sign-in is required"),
        (Error::InsufficientGp, "insufficient GP"),
        (
            Error::MissingLocation(Box::new(response())),
            "the response has no Location",
        ),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text);
    }
}

#[test]
fn a_cookie_error_shows_its_class() {
    let failure = ehviewer_net::cookie::server::parse_server_set_cookie_header("$a=1")
        .expect_err("a header of only `$` names has no cookie");
    assert_eq!(
        Error::Cookie(failure).to_string(),
        "cookie: NoSuchElementException"
    );
    let failure =
        ehviewer_net::cookie::server::parse_server_set_cookie_header("s=1%2Z; $x-enc=URI_ENCODING")
            .expect_err("the value has a wrong escape");
    assert_eq!(
        Error::Cookie(failure).to_string(),
        "cookie: URLDecodeException"
    );
}
