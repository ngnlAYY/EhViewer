//! The site URL grammars the shell reads.

use ehviewer_domain::screen::shell::destination::{GalleryRef, Links, PageRef};
use ehviewer_net::gallery::list_url_parser::{
    GalleryListUrlParameters, GalleryListUrlSnapshot, GalleryListUrlState, parse,
};
use ehviewer_net::gallery::list_url_text;
use ehviewer_net::gallery::navigation::{self, GalleryNavigation, GalleryNavigationTarget};

/// The URL grammars of the site: gallery lists, gallery details and reader
/// pages. A list is the gallery-list state the list screen opens with.
#[derive(Clone, Copy, Debug, Default)]
pub struct SiteLinks;

impl SiteLinks {
    fn root(parameters: GalleryListUrlParameters) -> GalleryListUrlState {
        let snapshot = GalleryListUrlSnapshot {
            segments: Vec::new(),
            parameters,
        };
        parse(&snapshot)
            .ok()
            .flatten()
            .expect("the root path is always a list")
    }
}

impl Links for SiteLinks {
    type List = GalleryListUrlState;

    fn list(&self, url: &str) -> Option<GalleryListUrlState> {
        list_url_text::parse(url).ok().flatten()
    }

    fn detail(&self, url: &str, strict: bool) -> Option<GalleryRef> {
        match navigation::parse(GalleryNavigationTarget::Detail, url, strict)? {
            GalleryNavigation::Detail { gid, token } => Some(GalleryRef { gid, token }),
            GalleryNavigation::Page { .. } => None,
        }
    }

    fn page(&self, url: &str, strict: bool) -> Option<PageRef> {
        match navigation::parse(GalleryNavigationTarget::Page, url, strict)? {
            GalleryNavigation::Page {
                gid,
                token,
                page_index,
            } => Some(PageRef {
                gid,
                token,
                page_index,
            }),
            GalleryNavigation::Detail { .. } => None,
        }
    }

    fn keyword_list(&self, keyword: &str) -> GalleryListUrlState {
        Self::root(GalleryListUrlParameters {
            search: Some(keyword.to_owned()),
            ..GalleryListUrlParameters::default()
        })
    }

    fn image_search_list(&self, hash: &str) -> GalleryListUrlState {
        Self::root(GalleryListUrlParameters {
            image_hash: Some(hash.to_owned()),
            ..GalleryListUrlParameters::default()
        })
    }
}
