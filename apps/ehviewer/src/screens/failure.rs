//! The failures the screens show.

use std::error::Error;

use ehviewer_i18n::Str;
use ehviewer_screens::env::Failure;

/// The catalog key of the text that shows `error`, found on the error or on
/// the first site error or transfer timeout in its chain of sources.
fn key(error: &(dyn Error + 'static)) -> Option<Str> {
    let mut current = Some(error);
    while let Some(error) = current {
        if let Some(site) = error.downcast_ref::<ehviewer_engine::Error>() {
            return site.key();
        }
        if let Some(ehviewer_http::Error::Timeout) = error.downcast_ref::<ehviewer_http::Error>() {
            return Some(Str::ErrorTimeout);
        }
        current = error.source();
    }
    None
}

/// The failure that shows `error`: the catalog string of its key, localized
/// where the screen is rendered, or the error's own text.
pub(super) fn failure<E: Error + 'static>(error: E) -> Failure {
    Failure::of(key(&error), error.to_string())
}
