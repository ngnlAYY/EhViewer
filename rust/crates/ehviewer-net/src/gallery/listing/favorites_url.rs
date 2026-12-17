//! Pure favorites-list URL construction.
//!
//! This module owns the remote Favorites URL shape: selected gallery host,
//! category mapping, ordered query parameters, and percent-encoding. Cookies,
//! credentials, gallery tokens, and response bodies never enter it.

use url::Url;

const FAVORITES_PATH: &str = "favorites.php";
const FAVORITE_CATEGORY_ALL: i32 = -1;

/// Gallery site whose host the URL targets.
pub use crate::gallery::GallerySite as FavoritesSite;

/// Complete sanitized state needed to construct one remote favorites-list URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FavoritesUrlRequest {
    /// Gallery host to query.
    pub site: FavoritesSite,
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

fn append_non_blank(url: &mut Url, name: &str, value: Option<&str>) {
    if let Some(value) = value.filter(|value| !value.trim().is_empty()) {
        append(url, name, value);
    }
}

fn append(url: &mut Url, name: &str, value: &str) {
    url.query_pairs_mut().append_pair(name, value);
}

#[cfg(test)]
mod tests {
    use super::{FavoritesSite, FavoritesUrlPlan, FavoritesUrlRequest, build};

    #[test]
    fn maps_all_remote_and_non_remote_category_values_exactly() {
        let mut request = request();
        assert_eq!(
            build(&request).url,
            "https://e-hentai.org/favorites.php?favcat=all"
        );

        request.site = FavoritesSite::ExHentai;
        request.favorite_category = 3;
        assert_eq!(
            build(&request).url,
            "https://exhentai.org/favorites.php?favcat=3"
        );

        for category in [-3, -2, 10, i32::MAX] {
            request.favorite_category = category;
            assert_eq!(build(&request).url, "https://exhentai.org/favorites.php");
        }
    }

    #[test]
    fn preserves_complete_query_order_and_blank_omission() {
        let mut request = request();
        request.favorite_category = 9;
        request.keyword = Some("cats & dogs".to_owned());
        request.previous = Some("10 & old".to_owned());
        request.next = Some("20".to_owned());
        request.seek = Some("2026-08-03 10:20".to_owned());
        assert_eq!(
            build(&request).url,
            "https://e-hentai.org/favorites.php?favcat=9&f_search=cats+%26+dogs&prev=10+%26+old&next=20&seek=2026-08-03+10%3A20"
        );

        request.keyword = Some("  ".to_owned());
        request.previous = Some("\t".to_owned());
        request.next = Some(String::new());
        request.seek = None;
        assert_eq!(
            build(&request).url,
            "https://e-hentai.org/favorites.php?favcat=9"
        );
    }

    #[test]
    fn form_encodes_special_and_unicode_query_values() {
        let mut request = request();
        request.favorite_category = -2;
        request.keyword = Some("%#?+ / 日本語".to_owned());
        request.previous = Some("before+one".to_owned());
        assert_eq!(
            build(&request).url,
            "https://e-hentai.org/favorites.php?f_search=%25%23%3F%2B+%2F+%E6%97%A5%E6%9C%AC%E8%AA%9E&prev=before%2Bone"
        );
    }

    #[test]
    fn builds_the_planned_url_for_a_keyword_and_next_cursor() {
        let request = FavoritesUrlRequest {
            site: FavoritesSite::ExHentai,
            favorite_category: 4,
            keyword: Some("translated".to_owned()),
            previous: None,
            next: Some("20".to_owned()),
            seek: None,
        };
        assert_eq!(
            build(&request),
            FavoritesUrlPlan {
                url: "https://exhentai.org/favorites.php?favcat=4&f_search=translated&next=20"
                    .to_owned(),
            }
        );
    }

    fn request() -> FavoritesUrlRequest {
        FavoritesUrlRequest {
            site: FavoritesSite::Public,
            favorite_category: -1,
            keyword: None,
            previous: None,
            next: None,
            seek: None,
        }
    }
}
