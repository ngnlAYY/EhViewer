//! Pure favorites-list URL construction.
//!
//! This module owns the remote Favorites URL shape: selected gallery host,
//! category mapping, ordered query parameters, and percent-encoding. Cookies,
//! credentials, gallery tokens, and response bodies never enter it.

use url::Url;

use crate::gallery::GallerySite;
use crate::gallery::list_url::{append, append_non_blank};

const FAVORITES_PATH: &str = "favorites.php";
const FAVORITE_CATEGORY_ALL: i32 = -1;

/// Complete sanitized state needed to construct one remote favorites-list URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FavoritesUrlRequest {
    /// Gallery host to query.
    pub site: GallerySite,
    /// Favorite category: `-1` means all, `0..=9` means a remote slot,
    /// and every other value omits the `favcat` parameter.
    pub favorite_category: i32,
    /// Optional favorites search text, omitted when blank.
    pub keyword: Option<String>,
    /// Previous-page cursor, omitted when blank.
    pub previous: Option<String>,
    /// Next-page cursor, omitted when blank.
    pub next: Option<String>,
    /// Date cursor, omitted when blank.
    pub seek: Option<String>,
}

/// One fully encoded Favorites request target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FavoritesUrlPlan {
    /// HTTPS URL with the favorites path and ordered query parameters.
    pub url: String,
}

/// Constructs one remote favorites-list URL without session access.
#[must_use]
pub fn build(request: &FavoritesUrlRequest) -> FavoritesUrlPlan {
    let mut url = base_url(request.site.host());
    if (0..=9).contains(&request.favorite_category) {
        append(&mut url, "favcat", &request.favorite_category.to_string());
    } else if request.favorite_category == FAVORITE_CATEGORY_ALL {
        append(&mut url, "favcat", "all");
    }
    append_non_blank(&mut url, "f_search", request.keyword.as_deref());
    append_non_blank(&mut url, "prev", request.previous.as_deref());
    append_non_blank(&mut url, "next", request.next.as_deref());
    append_non_blank(&mut url, "seek", request.seek.as_deref());
    FavoritesUrlPlan { url: url.into() }
}

fn base_url(host: &str) -> Url {
    Url::parse(&format!("https://{host}/{FAVORITES_PATH}"))
        .expect("source-controlled Favorites hosts and path must form a valid HTTPS URL")
}

#[cfg(test)]
mod tests;
