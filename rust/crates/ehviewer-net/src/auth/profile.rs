//! Authenticated account-profile response parsing.

use url::Url;

use crate::Error;
use crate::error::invalid;
use crate::exchange::FORUMS_ORIGIN;
use crate::html::{first_by_class, first_descendant_attr, handle_attr, parse as parse_html};
use crate::text::unescape;
use ehviewer_domain::contracts::AccountProfile;

/// Extracts the authenticated user's profile URL from the forum landing page.
///
/// # Errors
///
/// Returns [`Error::NeedLogin`] when the authenticated user-links section or
/// its first link is absent, and [`Error::Other`] for HTML too long or too deeply
/// nested to parse.
pub fn parse_url(html: &str) -> Result<String, Error> {
    let dom = parse_html(html, false)?;
    let parser = dom.parser();
    dom.get_element_by_id("userlinks")
        .and_then(|handle| handle.get(parser))
        .and_then(|node| node.as_tag())
        .and_then(|tag| tag.query_selector(parser, "a"))
        .and_then(|mut links| handle_attr(links.next()?, parser, "href"))
        .map(str::to_owned)
        .ok_or(Error::NeedLogin)
}

/// Parses the forum profile page into account presentation data.
///
/// Relative avatar paths are resolved against the forum origin. Missing and
/// blank avatars are valid; a missing profile row or display-name node is a
/// malformed response.
///
/// # Errors
///
/// Returns [`Error::Other`] when HTML parsing fails or required profile fields
/// are absent.
pub fn parse(html: &str) -> Result<AccountProfile, Error> {
    let dom = parse_html(html, false)?;
    let parser = dom.parser();
    let row = first_by_class(&dom, "row1").ok_or_else(|| invalid("profile row is missing"))?;
    let mut sections = row
        .as_tag()
        .and_then(|tag| tag.query_selector(parser, "div"))
        .into_iter()
        .flatten();
    let display_node = sections
        .next()
        .and_then(|handle| handle.get(parser))
        .ok_or_else(|| invalid("profile display name is missing"))?;
    let raw_name = display_node.inner_text(parser);
    let display_name = unescape(&raw_name)
        .as_deref()
        .unwrap_or(&raw_name)
        .trim()
        .to_owned();
    if display_name.is_empty() {
        return Err(invalid("profile display name is empty"));
    }

    let avatar = sections
        .next()
        .and_then(|handle| handle.get(parser))
        .and_then(|node| first_descendant_attr(node, parser, "src"))
        .and_then(normalize_avatar);
    Ok(AccountProfile {
        display_name,
        avatar,
    })
}

fn normalize_avatar(source: &str) -> Option<String> {
    if source.trim().is_empty() {
        return None;
    }
    let origin = Url::parse(FORUMS_ORIGIN).ok()?;
    origin.join(source).ok().map(String::from)
}

#[cfg(test)]
mod tests;
