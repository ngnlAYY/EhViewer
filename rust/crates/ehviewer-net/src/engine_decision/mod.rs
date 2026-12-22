//! The decisions the HTTP engine makes around its exchanges:
//! - whether a response landed on the forums' login bounce;
//! - what the original-image response's `Location` means;
//! - whether the torrent key needs `home.php`, and its prefix;
//! - whether the archive list needs the GP funds;
//! - whether a favorites category is valid;
//! - the pause between favorites added one by one;
//! - how the gallery metadata of a list is batched;
//! - when an archive download is asked for again.
//!
//! The caller passes the facts it read from the response, such as a URL's
//! first path segment, and acts on the outcome.

use std::fmt;

use crate::gallery::GallerySite;

/// The first path segment of the page the forums send a signed-out user to.
pub const LOGIN_BOUNCE: &str = "bounce_login.php";
/// The pause between the starts of two favorites added one by one
/// (FooIbar/EhViewer#1190: items added faster duplicate when sorted by time).
pub const FAVORITE_ADD_INTERVAL_MILLIS: i64 = 1000;
/// The most galleries one `gdata` metadata request names.
pub const METADATA_ITEMS_PER_REQUEST: usize = 25;
/// The most metadata requests in flight at once, one wave.
pub const METADATA_REQUESTS_PER_WAVE: usize = 5;
/// The pause before every metadata wave after the first.
pub const METADATA_WAVE_DELAY_MILLIS: u64 = 5_000;
/// The pause before an archive the site has not prepared is asked for again.
pub const ARCHIVE_RETRY_DELAY_MILLIS: u64 = 1_000;

/// What to do with a response about to be parsed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Response {
    /// Parse the body.
    Parse,
    /// The user is signed out.
    NotLoggedIn,
}

/// What the original-image response's `Location` means.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OriginalImage {
    /// Return the `Location`.
    Location,
    /// The funds do not cover the original image.
    InsufficientGp,
    /// No `Location`: read the body as text and classify it as a session
    /// failure, with insufficient GP as the cause.
    MissingLocation,
}

/// A favorites category outside `-1` and `0..=9`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidCategory(pub i32);

impl fmt::Display for InvalidCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Invalid dstCat: {}", self.0)
    }
}

impl std::error::Error for InvalidCategory {}

fn is_login_bounce(segment: Option<&str>) -> bool {
    segment == Some(LOGIN_BOUNCE)
}

/// Decides a response from its final URL's first path segment.
#[must_use]
pub fn response(first_segment: Option<&str>) -> Response {
    if is_login_bounce(first_segment) {
        Response::NotLoggedIn
    } else {
        Response::Parse
    }
}

/// Decides the original-image response from its `Location` header and that
/// location's first path segment.
#[must_use]
pub fn original_image(
    location: Option<&str>,
    location_first_segment: Option<&str>,
) -> OriginalImage {
    match location {
        None => OriginalImage::MissingLocation,
        Some(_) if is_login_bounce(location_first_segment) => OriginalImage::InsufficientGp,
        Some(_) => OriginalImage::Location,
    }
}

/// The torrent key's prefix, or `None` when the user is signed out and the
/// request is skipped.
#[must_use]
pub fn torrent_key_prefix(user_id: Option<&str>) -> Option<String> {
    user_id.map(|id| format!("{id}x"))
}

/// Whether the archive list needs the GP funds read first.
#[must_use]
pub fn archive_list_needs_funds(site: GallerySite) -> bool {
    site == GallerySite::ExHentai
}

/// Checks a destination favorites category: `-1` removes, `0..=9` selects.
///
/// # Errors
/// Returns [`InvalidCategory`] for any other value.
pub fn check_favorite_category(category: i32) -> Result<(), InvalidCategory> {
    if category == -1 || (0..=9).contains(&category) {
        Ok(())
    } else {
        Err(InvalidCategory(category))
    }
}

#[cfg(test)]
mod tests;
