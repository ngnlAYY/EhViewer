//! Reader image-source response parsing.

use crate::error::invalid;
use ehviewer_domain::contracts::ReaderPage;

use crate::Error;
use crate::html::captures_from;

/// Parses the image URLs and retry keys embedded in one reader-page response.
///
/// Direct gallery-page HTML is attempted first. If its required image markup is
/// absent and the response contains JSON escape characters, the parser retries
/// after removing backslashes to read the `showpage` API's JSON-escaped fragments.
///
/// # Errors
///
/// Returns [`Error::IpBanned`] when the response contains no HTML fragment,
/// or [`Error::Other`] when required image markup is absent.
pub fn parse(input: &str) -> Result<ReaderPage, Error> {
    match parse_html_fragment(input) {
        Ok(page) => Ok(page),
        Err(Error::Other(_)) if input.contains('\\') => {
            let normalized = input
                .chars()
                .filter(|character| *character != '\\')
                .collect::<String>();
            parse_html_fragment(&normalized)
        }
        Err(error) => Err(error),
    }
}

fn parse_html_fragment(input: &str) -> Result<ReaderPage, Error> {
    if !input.contains('<') {
        return Err(Error::IpBanned(input.to_owned()));
    }
    let image_url = captures_from(regex!(r#"<img[^>]*src="([^"]+)" style"#), input, "<img")
        .map(|captures| decode_entities(&captures[1]))
        .ok_or_else(|| invalid("reader page image URL is missing"))?;
    let skip_hath_key = captures_from(
        regex!(r#"onclick="return nl\('([^)]+)'\)"#),
        input,
        r#"onclick="return nl('"#,
    )
    .map(|captures| captures[1].to_owned());
    let original_image_url = input
        .contains("/fullimg/")
        .then(|| {
            let regex = regex!(r#"<a href="([^"]+/fullimg/[^"]+)">"#);
            captures_from(regex, input, r#"<a href=""#)
        })
        .flatten()
        .map(|captures| decode_entities(&captures[1]));
    let show_key = captures_from(
        regex!(r#"var showkey="([0-9a-z]+)";"#),
        input,
        r#"var showkey=""#,
    )
    .map(|captures| captures[1].to_owned());

    Ok(ReaderPage {
        image_url,
        skip_hath_key,
        original_image_url,
        show_key,
    })
}

fn decode_entities(raw: &str) -> String {
    crate::text::unescape_site_entities(raw).into_owned()
}

#[cfg(test)]
mod tests;
