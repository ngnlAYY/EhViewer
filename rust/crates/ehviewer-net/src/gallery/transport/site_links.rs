//! The site URL grammars the shell reads.

use crate::gallery::list_url_parser::{self, GalleryListUrlState};
use crate::gallery::navigation;
use ehviewer_domain::destination::{GalleryRef, Links, PageRef};

/// The URL grammars of the site: gallery lists, gallery details and reader
/// pages. A list is the gallery-list state the list screen opens with.
#[derive(Clone, Copy, Debug, Default)]
pub struct SiteLinks;

/// The root list whose only query field is `name`.
fn root(name: &str, value: &str) -> GalleryListUrlState {
    list_url_parser::root(|field| (field == name).then(|| value.to_owned()))
}

impl Links for SiteLinks {
    type List = GalleryListUrlState;

    fn list(&self, url: &str) -> Option<GalleryListUrlState> {
        list_url_parser::parse(url).ok().flatten()
    }

    fn detail(&self, url: &str, strict: bool) -> Option<GalleryRef> {
        navigation::detail(url, strict)
    }

    fn page(&self, url: &str, strict: bool) -> Option<PageRef> {
        navigation::page(url, strict)
    }

    fn keyword_list(&self, keyword: &str) -> GalleryListUrlState {
        root("f_search", keyword)
    }

    fn image_search_list(&self, hash: &str) -> GalleryListUrlState {
        root("f_shash", hash)
    }
}

#[cfg(test)]
mod tests;
