use super::*;

fn url(text: &str) -> Url {
    text.parse().unwrap()
}

#[test]
fn the_five_redirect_statuses_redirect() {
    for status in [301, 302, 303, 307, 308] {
        assert!(is_redirect(status));
    }
    for status in [200, 300, 304, 305, 306, 404] {
        assert!(!is_redirect(status));
    }
}

#[test]
fn only_absolute_http_urls_with_a_host_parse() {
    assert!(parse_url("https://e-hentai.org/x").is_ok());
    assert!(parse_url("http://127.0.0.1:1/").is_ok());
    for bad in [
        "",
        "/relative",
        "ftp://h/x",
        "data:text/plain,x",
        "https://",
    ] {
        assert!(matches!(parse_url(bad), Err(Error::InvalidUrl)), "{bad}");
    }
}

#[test]
fn a_location_resolves_against_the_current_url() {
    let current = url("https://h.test/a/b?q=1");
    for (location, expected) in [
        (Some("/c"), "https://h.test/c"),
        (Some("d?e=2"), "https://h.test/a/d?e=2"),
        (Some("http://o.test/x"), "http://o.test/x"),
        (None, "https://h.test/a/b?q=1"),
    ] {
        assert_eq!(
            redirect_target(&current, location).unwrap().as_str(),
            expected
        );
    }
    assert!(matches!(
        redirect_target(&current, Some("ftp://h/x")),
        Err(Error::InvalidUrl)
    ));
    assert!(matches!(
        redirect_target(&current, Some("http://[::1")),
        Err(Error::InvalidUrl)
    ));
}

#[test]
fn the_first_segment_reads_urls_and_paths() {
    for (reference, segment) in [
        (
            "https://forums.e-hentai.org/bounce_login.php?x=1",
            "bounce_login.php",
        ),
        ("https://h.test/", ""),
        ("https://h.test", ""),
        ("/bounce_login.php", "bounce_login.php"),
        ("bounce_login.php?a=b", "bounce_login.php"),
        ("g/1/2#f", "g"),
        ("", ""),
    ] {
        assert_eq!(first_segment(reference), segment, "{reference}");
    }
}
