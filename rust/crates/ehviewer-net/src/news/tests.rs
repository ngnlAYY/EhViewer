use ehviewer_domain::contracts::NewsPage;

use super::parse;
use crate::Error;

const NEWS_PAGE: &str = include_str!("../../test_data/news.html");

#[test]
fn parses_nested_event_markup_from_the_offline_fixture() {
    assert_eq!(
        parse(NEWS_PAGE),
        Ok(NewsPage {
            event_html: Some("<strong>Event &amp; reward</strong>".to_owned()),
        })
    );
}

#[test]
fn preserves_missing_and_empty_event_panes() {
    assert_eq!(
        parse("<!doctype html><html><body></body></html>"),
        Ok(NewsPage { event_html: None })
    );
    assert_eq!(
        parse("<!doctype html><html><body><div id='eventpane'></div></body></html>"),
        Ok(NewsPage {
            event_html: Some(String::new()),
        })
    );
}

#[test]
fn rejects_non_html_without_copying_the_response_into_the_error() {
    let secret_body = "session=secret-news-body";
    let error = parse(secret_body).unwrap_err();
    assert_eq!(
        error,
        Error::IpBanned("news response is not HTML".to_owned())
    );
    assert!(!error.to_string().contains(secret_body));
}
