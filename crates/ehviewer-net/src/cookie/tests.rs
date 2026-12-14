use super::{Cookie, CookieEncoding, CookieError, CookieErrorKind, corpus};

#[test]
fn every_case_belongs_to_an_owner() {
    let mut count = 0;
    for op in corpus::ops() {
        count += 1;
        assert!(
            matches!(
                op,
                "encode" | "decode" | "date" | "client" | "split" | "setcookie" | "digits"
            ) || op.starts_with("encval:")
                || op.starts_with("decval:"),
            "{op}"
        );
    }
    assert_eq!(count, 313);
}

#[test]
fn encodings_round_trip_through_their_constant_names() {
    for (encoding, name) in [
        (CookieEncoding::Raw, "RAW"),
        (CookieEncoding::Dquotes, "DQUOTES"),
        (CookieEncoding::UriEncoding, "URI_ENCODING"),
        (CookieEncoding::Base64Encoding, "BASE64_ENCODING"),
    ] {
        assert_eq!(encoding.name(), name);
        assert_eq!(CookieEncoding::value_of(name), Ok(encoding));
    }
    let error = CookieEncoding::value_of("raw").unwrap_err();
    assert_eq!(error.kind, CookieErrorKind::IllegalArgument);
    assert_eq!(
        error.message,
        "No enum constant io.ktor.http.CookieEncoding.raw"
    );
}

#[test]
fn a_new_cookie_has_ktor_defaults() {
    let cookie = Cookie::new("ipb_member_id", "1");
    assert_eq!(
        cookie,
        Cookie {
            name: "ipb_member_id".to_owned(),
            value: "1".to_owned(),
            encoding: CookieEncoding::UriEncoding,
            max_age: None,
            expires: None,
            domain: None,
            path: None,
            secure: false,
            http_only: false,
            extensions: Vec::new(),
        }
    );
}

#[test]
fn errors_name_the_exception_class() {
    for (kind, class) in [
        (CookieErrorKind::IllegalArgument, "IllegalArgumentException"),
        (CookieErrorKind::NoSuchElement, "NoSuchElementException"),
        (CookieErrorKind::NumberFormat, "NumberFormatException"),
        (CookieErrorKind::UrlDecode, "URLDecodeException"),
    ] {
        assert_eq!(kind.class_name(), class);
        let error = CookieError::new(kind, "message");
        assert_eq!(error.to_string(), format!("{class}: message"));
        assert!(std::error::Error::source(&error).is_none());
    }
}
