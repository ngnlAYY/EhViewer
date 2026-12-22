//! Remote Favorites-page response parsing.
//!
//! This module owns the category panel and Gallery List HTML grammar. HTTP,
//! cookies, local favorites and paging state stay with the caller. The same
//! parser reads a completed batch mutation response without replaying it.

use ehviewer_domain::contracts::GalleryFavoritesPage;

use tl::{Parser, VDom};

use crate::Error;
use crate::gallery::list;
use crate::html::{is_document, parse as parse_html};
use crate::text::unescape;

const INVALID_RESPONSE: &str = "Gallery favorites response is invalid";

/// Parses category names/counts and the shared Gallery List page.
///
/// Category rows follow the site's unusual layout: `.fp` rows are filtered in source order, ordinal 10 is always skipped, names
/// are XML-unescaped then trimmed, counts use strict signed-`i32` parsing, and the
/// filtered result must contain exactly ten pairs. Missing direct children are
/// treated as an invalid response.
///
/// # Errors
///
/// Returns a fixed [`Error::Invalid`] when the HTML or category panel is invalid.
/// Non-HTML responses and Gallery List states preserve the typed errors
/// from [`list::parse`]. Source HTML is never copied into the fixed category error.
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
    Error::Invalid(INVALID_RESPONSE.to_owned())
}

#[cfg(test)]
mod tests;
