//! The gallery facts the spider reads and refreshes.

use ehviewer_domain::comic_info::{ComicInfoTagGroup, GalleryInfo};
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::request::{Navigation, navigation_url};

/// One gallery.
#[derive(Clone, Debug, PartialEq)]
pub struct Gallery {
    /// The list summary; `page_count` is the declared page count, which the
    /// queen replaces with the count it resolves.
    pub summary: GalleryItemSummary,
    /// The tags of the detail page, present only for a gallery that was
    /// opened; they replace the summary's simple tags in `ComicInfo.xml`.
    pub tag_groups: Option<Vec<ComicInfoTagGroup>>,
}

impl Gallery {
    /// The gallery as the `ComicInfo` projection reads it, with the address of
    /// its detail page on `site`.
    #[must_use]
    pub fn comic_source(&self, site: GallerySite) -> GalleryInfo {
        let summary = &self.summary;
        GalleryInfo {
            title: Some(summary.title.clone()),
            title_jpn: summary.title_japanese.clone(),
            web: navigation_url(
                site,
                &Navigation::Detail {
                    gid: summary.gallery_id,
                    token: summary.token.clone(),
                    index: 0,
                    all_comments: false,
                },
            ),
            rating: summary.rating,
            pages: summary.page_count,
            simple_language: summary.language.clone(),
            simple_tags: Some(summary.tags.clone()),
            tag_groups: self.tag_groups.clone(),
        }
    }
}
