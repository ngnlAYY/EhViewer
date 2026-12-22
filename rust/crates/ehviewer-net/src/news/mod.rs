//! News-page event-pane response parsing.
//!
//! This module owns only the remote `#eventpane` HTML grammar.

use ehviewer_domain::contracts::NewsPage;
use tl::{Parser, VDom};

use crate::Error;
use crate::html::{is_document, parse as parse_html};

/// Parses the optional event pane from one News response.
///
/// Missing panes return `None`; an existing empty pane returns `Some("")`.
/// Nested markup and entity text remain in the DOM parser's inner-HTML form.
///
/// # Errors
///
/// Returns [`Error::IpBanned`] with a fixed, body-free message when the
/// response is not HTML, and [`Error::Invalid`] when the HTML parser rejects
/// an unsupported input size. No response content is copied into diagnostics.
pub fn parse(html: &str) -> Result<NewsPage, Error> {
    let dom = parse_html(html, true)?;
    if !is_document(&dom) {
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
mod tests;
