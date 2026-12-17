use super::*;

fn url(text: &str) -> Url {
    text.parse().unwrap()
}

#[test]
fn the_request_header_is_the_stored_cookies_and_nw_on_the_public_site() {
    let jar = MemoryJar::new();
    assert_eq!(jar.request_header(&url("https://exhentai.org/")), None);
    assert_eq!(
        jar.request_header(&url("https://e-hentai.org/")).as_deref(),
        Some("nw=1")
    );
    jar.save_response(&url("https://exhentai.org/"), &["igneous=a b".to_owned()])
        .unwrap();
    assert_eq!(
        jar.request_header(&url("https://exhentai.org/")).as_deref(),
        Some("igneous=a+b")
    );
}

#[test]
fn a_response_stores_every_header_except_the_analytics_cookie() {
    let jar = MemoryJar::new();
    let here = url("http://a.test/");
    let headers = [
        "a=1, b=2".to_owned(),
        "__utmp=x".to_owned(),
        "c=3".to_owned(),
    ];
    jar.save_response(&here, &headers).unwrap();
    assert_eq!(jar.stored(&here).as_deref(), Some("a=1; b=2; c=3"));
}

#[test]
fn a_header_that_does_not_parse_stores_nothing() {
    let jar = MemoryJar::new();
    let here = url("http://a.test/");
    let error = jar.save_response(&here, &["a=1".to_owned(), "b=1; Max-Age=x".to_owned()]);
    assert!(matches!(error, Err(Error::Cookie(_))));
    assert_eq!(jar.stored(&here), None);
}
