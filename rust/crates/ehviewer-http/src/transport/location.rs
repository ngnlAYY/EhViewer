//! URLs of redirects and `Location` headers.

use url::Url;

use crate::error::Error;

/// How many redirects a plan follows.
pub(super) const MAX_REDIRECTS: u32 = 20;

/// Whether the status is one of the redirects the client follows: 301, 302,
/// 303, 307 and 308.
pub(super) fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// Parses an absolute `http` or `https` URL.
pub(super) fn parse_url(text: &str) -> Result<Url, Error> {
    Url::parse(text)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https") && url.has_host())
        .ok_or(Error::InvalidUrl)
}

/// The URL a redirect from `current` leads to: the `location` resolved
/// against `current`, or `current` itself when the response has none.
pub(super) fn redirect_target(current: &Url, location: Option<&str>) -> Result<Url, Error> {
    match location {
        None => Ok(current.clone()),
        Some(location) => current
            .join(location)
            .map_err(|_| Error::InvalidUrl)
            .and_then(|url| parse_url(url.as_str())),
    }
}

/// The first path segment of a URL: of an absolute URL's path, or of a
/// relative reference read as a path. The root has the empty segment.
pub(super) fn first_segment(reference: &str) -> String {
    let path = match Url::parse(reference) {
        Ok(url) => url.path().to_owned(),
        Err(_) => reference
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .to_owned(),
    };
    path.trim_start_matches('/')
        .split('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}

#[cfg(test)]
mod tests;
