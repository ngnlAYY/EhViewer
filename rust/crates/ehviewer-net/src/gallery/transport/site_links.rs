//! The site URL grammars the shell reads.

use crate::gallery::list_url_parser::{
    GalleryListUrlParameters, GalleryListUrlSnapshot, GalleryListUrlState, parse,
};
use crate::gallery::list_url_text;
use crate::gallery::navigation::{self, GalleryNavigation, GalleryNavigationTarget};
use ehviewer_domain::destination::{GalleryRef, Links, PageRef};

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_open_a_list_a_detail_or_a_page() {
        assert!(
            SiteLinks
                .list("https://e-hentai.org/?f_search=cat")
                .is_some()
        );
        assert_eq!(
            SiteLinks.detail("https://e-hentai.org/g/1/0123456789/", true),
            Some(GalleryRef {
                gid: 1,
                token: "0123456789".to_owned()
            })
        );
        assert_eq!(
            SiteLinks.page("https://e-hentai.org/s/0123456789/1-3", true),
            Some(PageRef {
                gid: 1,
                token: "0123456789".to_owned(),
                page_index: 2
            })
        );
    }

    #[test]
    fn urls_of_the_other_grammar_are_rejected() {
        assert_eq!(
            SiteLinks.page("https://e-hentai.org/g/1/0123456789/", true),
            None
        );
        assert_eq!(
            SiteLinks.detail("https://e-hentai.org/s/0123456789/1-1", true),
            None
        );
        assert_eq!(SiteLinks.list("not a url"), None);
    }

    #[test]
    fn searches_build_root_lists() {
        let keyword = SiteLinks.keyword_list("cat");
        assert_eq!(keyword.keyword.as_deref(), Some("cat"));
        let image = SiteLinks.image_search_list("abc");
        assert_eq!(image.image_hash.as_deref(), Some("abc"));
    }
}
