//! Authenticated account-profile response parsing.

use ehviewer_domain::contracts::AccountProfile;
use tl::ParserOptions;

use crate::Error;
use crate::html::{first_by_class, first_descendant_attr, handle_attr};
use crate::text::unescape;

const FORUMS_ORIGIN: &str = "https://forums.e-hentai.org";

/// Extracts the authenticated user's profile URL from the forum landing page.
///
/// # Errors
///
/// Returns [`Error::NeedLogin`] when the authenticated user-links section or
/// its first link is absent. Malformed HTML syntax returns [`Error::Failed`].
pub fn parse_url(html: &str) -> Result<String, Error> {
    let dom = parse_html(html, "profile URL")?;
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
/// Returns [`Error::Failed`] when HTML parsing fails or required profile fields
/// are absent.
pub fn parse(html: &str) -> Result<AccountProfile, Error> {
    let dom = parse_html(html, "profile")?;
    let parser = dom.parser();
    let row =
        first_by_class(&dom, "row1").ok_or_else(|| Error::failed("profile row is missing"))?;
    let Some(mut sections) = row
        .as_tag()
        .and_then(|tag| tag.query_selector(parser, "div"))
    else {
        return Err(Error::failed("profile fields are missing"));
    };
    let display_node = sections
        .next()
        .and_then(|handle| handle.get(parser))
        .ok_or_else(|| Error::failed("profile display name is missing"))?;
    let raw_name = display_node.inner_text(parser);
    let display_name = unescape(&raw_name)
        .as_deref()
        .unwrap_or(&raw_name)
        .trim()
        .to_owned();
    if display_name.is_empty() {
        return Err(Error::failed("profile display name is empty"));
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

fn parse_html<'a>(html: &'a str, context: &str) -> Result<tl::VDom<'a>, Error> {
    match tl::parse(html, ParserOptions::default()) {
        Ok(dom) => Ok(dom),
        Err(error) => Err(Error::Failed(format!("invalid {context} HTML: {error}"))),
    }
}

fn normalize_avatar(url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        url.to_owned()
    } else {
        format!("{FORUMS_ORIGIN}/{}", url.trim_start_matches('/'))
    }
}

#[cfg(test)]
mod tests {
    use super::{parse, parse_url};
    use crate::Error;

    const PROFILE_URL: &str = include_str!("../../../../test_data/profile_url.html");
    const PROFILE: &str = include_str!("../../test_data/auth/profile.html");
    #[test]
    fn parses_profile_url_and_reports_missing_login() {
        assert_eq!(
            parse_url(PROFILE_URL).expect("profile URL fixture should parse"),
            "https://forums.e-hentai.org/index.php?showuser=6"
        );
        assert_eq!(
            parse_url("<!doctype html><html><body></body></html>"),
            Err(Error::NeedLogin)
        );
    }

    #[test]
    fn parses_display_name_and_relative_or_absolute_avatar() {
        let relative = parse(PROFILE).expect("profile fixture should parse");
        assert_eq!(relative.display_name, "Reader & Artist");
        assert_eq!(
            relative.avatar.as_deref(),
            Some("https://forums.e-hentai.org/ehgt/avatar.png")
        );

        let absolute = PROFILE.replace("/ehgt/avatar.png", "https://cdn.example/avatar.png");
        assert_eq!(
            parse(&absolute)
                .expect("absolute avatar should parse")
                .avatar
                .as_deref(),
            Some("https://cdn.example/avatar.png")
        );

        let bare_relative = PROFILE.replace("/ehgt/avatar.png", "avatar.png");
        assert_eq!(
            parse(&bare_relative)
                .expect("bare relative avatar should parse")
                .avatar
                .as_deref(),
            Some("https://forums.e-hentai.org/avatar.png")
        );
    }

    #[test]
    fn accepts_missing_avatar_and_rejects_missing_or_empty_name() {
        let without_avatar = PROFILE.replace("<img src=\"/ehgt/avatar.png\">", "");
        assert_eq!(
            parse(&without_avatar).expect("avatar is optional").avatar,
            None
        );
        assert_eq!(
            parse("<!doctype html><html><body></body></html>"),
            Err(Error::failed("profile row is missing"))
        );
        assert_eq!(
            parse("<!doctype html><html><body><section class='row1'></section></body></html>"),
            Err(Error::failed("profile display name is missing"))
        );
        let empty = PROFILE.replace("Reader &amp; Artist", "   ");
        assert_eq!(
            parse(&empty),
            Err(Error::failed("profile display name is empty"))
        );
    }
}
