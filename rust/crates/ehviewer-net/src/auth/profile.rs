//! Authenticated account-profile response parsing.

use crate::Error;
use crate::html::{first_by_class, first_descendant_attr, handle_attr, parse as parse_html};
use crate::text::unescape;
use ehviewer_domain::contracts::AccountProfile;

const FORUMS_ORIGIN: &str = "https://forums.e-hentai.org";

/// Extracts the authenticated user's profile URL from the forum landing page.
///
/// # Errors
///
/// Returns [`Error::NeedLogin`] when the authenticated user-links section or
/// its first link is absent. Malformed HTML syntax returns [`Error::Invalid`].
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
/// Relative avatar paths are resolved against the forum origin. Missing avatars
/// are valid; a missing profile row or display-name node is a malformed response.
///
/// # Errors
///
/// Returns [`Error::Invalid`] when HTML parsing fails or required profile fields
/// are absent.
pub fn parse(html: &str) -> Result<AccountProfile, Error> {
    let dom = parse_html(html, false)?;
    let parser = dom.parser();
    let row =
        first_by_class(&dom, "row1").ok_or_else(|| Error::invalid("profile row is missing"))?;
    let mut sections = row
        .as_tag()
        .and_then(|tag| tag.query_selector(parser, "div"))
        .into_iter()
        .flatten();
    let display_node = sections
        .next()
        .and_then(|handle| handle.get(parser))
        .ok_or_else(|| Error::invalid("profile display name is missing"))?;
    let raw_name = display_node.inner_text(parser);
    let display_name = unescape(&raw_name)
        .as_deref()
        .unwrap_or(&raw_name)
        .trim()
        .to_owned();
    if display_name.is_empty() {
        return Err(Error::invalid("profile display name is empty"));
    }

    let avatar = sections
        .next()
        .and_then(|handle| handle.get(parser))
        .and_then(|node| first_descendant_attr(node, parser, "src"))
        .map(normalize_avatar);
    Ok(AccountProfile {
        display_name,
        avatar,
    })
}

fn normalize_avatar(url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        url.to_owned()
    } else {
        format!("{FORUMS_ORIGIN}/{}", url.trim_start_matches('/'))
    }
}

#[cfg(test)]
mod tests;
