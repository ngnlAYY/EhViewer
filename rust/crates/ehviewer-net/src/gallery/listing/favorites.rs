//! Remote Favorites-page response parsing: the category panel and the gallery
//! list.

use ehviewer_domain::contracts::GalleryFavoritesPage;

use tl::{Parser, VDom};

use crate::Error;
use crate::gallery::list;
use crate::html::{is_document, parse as parse_html};
use crate::text::unescape;

const INVALID_RESPONSE: &str = "Gallery favorites response is invalid";

/// Parses category names/counts and the shared Gallery List page.
///
/// A category row is an `.fp` element with the count in its second child node and
/// the name, unescaped and trimmed, in its sixth. The element at index 10 is
/// skipped, rows that do not parse are dropped, and exactly ten must remain.
///
/// # Errors
///
/// Returns a fixed [`Error::Other`] when the HTML or category panel is invalid.
/// Non-HTML responses and Gallery List states give the typed errors of
/// [`list::parse`].
pub fn parse(html: &str) -> Result<GalleryFavoritesPage, Error> {
    let dom = parse_html(html, false)?;
    if !is_document(&dom) {
        return Err(Error::IpBanned(html.to_owned()));
    }
    parse_dom(&dom, dom.parser())
}

fn parse_dom(dom: &VDom<'_>, parser: &Parser<'_>) -> Result<GalleryFavoritesPage, Error> {
    let pairs = dom
        .get_elements_by_class_name("fp")
        .enumerate()
        .filter_map(|(index, handle)| {
            if index == 10 {
                return None;
            }
            let children = handle.get(parser)?.children()?;
            let direct = children.top();
            let name = direct.get(5)?.get(parser)?.inner_text(parser);
            let name = unescape(&name).ok()?.trim().to_owned();
            let count = direct
                .get(1)?
                .get(parser)?
                .inner_text(parser)
                .parse::<i32>()
                .ok()?;
            Some((name, count))
        })
        .collect::<Vec<_>>();
    if pairs.len() != 10 {
        return Err(invalid_response());
    }
    let (categories, counts) = pairs.into_iter().unzip();
    let page = list::parse_dom(dom, parser)?;
    Ok(GalleryFavoritesPage {
        categories,
        counts,
        page,
    })
}

fn invalid_response() -> Error {
    Error::Other(INVALID_RESPONSE.to_owned())
}

#[cfg(test)]
mod tests;
