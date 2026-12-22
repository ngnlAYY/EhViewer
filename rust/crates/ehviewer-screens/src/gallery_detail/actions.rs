//! The favorite button, removing a download and the comments of the body.

use ehviewer_domain::destination::{Links as _, url_destination};
use ehviewer_net::gallery::site_links::SiteLinks;

use super::view::{CommentsFooter, CommentsPreview, open_reader};
use super::{GalleryDetailModel, Shown};
use crate::navigator::Target;

/// How many comments the body previews.
const PREVIEWED: usize = 2;
/// The prefix of a link that anchors a comment.
const COMMENT_ANCHOR: &str = "#c";

impl GalleryDetailModel {
    /// The favorite button: changes the favorite status where the default
    /// slot says, or asks where to put the gallery.
    pub fn favorite(&mut self) {
        if let Some(gallery) = self.summary().cloned() {
            self.actions.favorite(gallery);
        }
    }

    /// Asks to remove the gallery's download.
    pub(super) fn ask_remove(&mut self) {
        if let Some(gallery) = self.summary().cloned() {
            self.actions.remove(gallery);
        }
    }

    /// The comments the body previews, when the page loaded and the setting
    /// shows them. They stand while
    /// [`page_revision`](Self::page_revision) does.
    #[must_use]
    pub fn comments_preview(&self) -> Option<CommentsPreview> {
        let Shown::Detail(page) = &self.shown else {
            return None;
        };
        self.details.show_comments().then(|| CommentsPreview {
            comments: page
                .comments
                .comments
                .iter()
                .take(PREVIEWED)
                .cloned()
                .collect(),
            footer: match page.comments.comments.len() {
                0 => CommentsFooter::NoComments,
                count if count <= PREVIEWED => CommentsFooter::NoMoreComments,
                _ => CommentsFooter::MoreComments,
            },
        })
    }

    /// A comment, its author or the footer of the preview was tapped: opens
    /// the comments.
    pub fn comments_tapped(&mut self) {
        self.base.navigate(Target::GalleryComments {
            gid: self.gallery_id,
        });
    }

    /// A link of a previewed comment was tapped: a comment anchor opens the
    /// comments, a page of this gallery the reader, anything else the
    /// application's screen for it or the browser.
    pub fn comment_link(&mut self, url: &str) {
        if url.starts_with(COMMENT_ANCHOR) {
            self.comments_tapped();
        } else if let (Shown::Detail(page), Some(link)) = (&self.shown, SiteLinks.page(url, true))
            && link.gid == self.gallery_id
        {
            self.base
                .command(open_reader(&page.detail.gallery_info, link.page_index));
        } else if let Some(destination) = url_destination(&SiteLinks, url) {
            self.base.navigate(destination);
        } else {
            self.browse(url.to_owned());
        }
        self.base.bump();
    }
}
