//! News-page event-pane response parsing.
//!
//! This module owns only the remote `#eventpane` HTML grammar.

use ehviewer_domain::contracts::NewsPage;
use tl::{Parser, ParserOptions, VDom};

use crate::Error;

/// Parses the optional event pane from one News response.
///
/// Missing panes return `None`; an existing empty pane returns `Some("")`.
/// Nested markup and entity text remain in the DOM parser's inner-HTML form.
///
/// # Errors
///
/// Returns [`Error::IpBanned`] with a fixed, body-free message when the
/// response is not HTML, and [`Error::Failed`] when the HTML parser rejects
/// an unsupported input size. No response content is copied into diagnostics.
pub fn parse(html: &str) -> Result<NewsPage, Error> {
    let Ok(dom) = tl::parse(html, ParserOptions::default().track_ids()) else {
        return Err(Error::failed("news response HTML is invalid"));
    };
    if dom.version().is_none() {
        return Err(Error::IpBanned("news response is not HTML".to_owned()));
    }

    Ok(NewsPage {
        event_html: event_html(&dom, dom.parser()),
    })
}

/// Extracts the shared event-pane grammar for News and Gallery Detail.
pub(crate) fn event_html(dom: &VDom<'_>, parser: &Parser<'_>) -> Option<String> {
    dom.get_element_by_id("eventpane")
        .and_then(|handle| handle.get(parser))
        .map(|node| node.inner_html(parser).into_owned())
}

#[cfg(test)]
mod tests {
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
}
