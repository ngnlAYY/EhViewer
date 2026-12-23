//! The comments screen's side of the host over the services.

use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_domain::contracts::{GalleryCommentVote, GalleryCommentsPage, GalleryDetailPage};
use ehviewer_domain::gallery_actions::Direction;
use ehviewer_domain::gallery_filter::Mode;
use ehviewer_http::ApiKey;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::request::{Navigation, navigation_url};
use ehviewer_screens::env::{Comments, Failure, Work};
use ehviewer_storage::lists::Filter;

use super::blocking::offload;
use super::detail_reads;
use super::failure::failure;
use crate::services::EventNotices;

/// The comments of a gallery over the data services.
pub(super) struct Discussion {
    pub data: Arc<Data>,
    /// Where the event pane of a detail page is posted.
    pub notices: Option<Arc<dyn EventNotices>>,
}

impl Discussion {
    fn site(&self) -> GallerySite {
        self.data.settings().gallery_site_or_default()
    }

    fn url(&self, gallery_id: i64, token: &str, all_comments: bool) -> String {
        navigation_url(
            self.site(),
            &Navigation::Detail {
                gid: gallery_id,
                token: token.to_owned(),
                index: 0,
                all_comments,
            },
        )
    }
}

impl Comments for Discussion {
    fn load_all(
        &self,
        gallery_id: i64,
        token: String,
    ) -> Work<Result<GalleryCommentsPage, Failure>> {
        let url = self.url(gallery_id, &token, true);
        let data = Arc::clone(&self.data);
        let notices = self.notices.clone();
        Box::pin(async move {
            detail_reads::read(&data, notices, &url)
                .await
                .map(|page| page.comments)
                .map_err(failure)
        })
    }

    fn post(
        &self,
        gallery_id: i64,
        token: String,
        comment: String,
        comment_id: Option<i64>,
    ) -> Work<Result<GalleryCommentsPage, Failure>> {
        let url = self.url(gallery_id, &token, false);
        let site = self.site();
        let data = Arc::clone(&self.data);
        Box::pin(async move {
            let mut page = data
                .engine()
                .comment_gallery(site, &url, &comment, comment_id)
                .await
                .map_err(failure)?;
            let comments = std::mem::take(&mut page.comments);
            page.comments =
                offload(move || data.filter_comments(comments).map_err(failure)).await?;
            Ok(page)
        })
    }

    fn vote(
        &self,
        page: Arc<GalleryDetailPage>,
        comment_id: i64,
        up: bool,
    ) -> Work<Result<GalleryCommentVote, Failure>> {
        let site = self.site();
        let data = Arc::clone(&self.data);
        let direction = if up { Direction::Up } else { Direction::Down };
        Box::pin(async move {
            let info = &page.detail.gallery_info;
            let key = ApiKey::new(
                page.detail.api_uid,
                page.detail.api_key.clone().unwrap_or_default(),
            );
            data.engine()
                .vote_comment(
                    site,
                    &key,
                    info.gallery_id,
                    &info.token,
                    comment_id,
                    direction.comment_vote(),
                )
                .await
                .map_err(failure)
        })
    }

    fn filter_commenter(&self, commenter: &str) -> Result<(), Failure> {
        self.data
            .add_filter(&Filter {
                mode: Mode::Commenter,
                text: commenter.to_owned(),
                enable: true,
                id: None,
            })
            .map(|_| ())
            .map_err(failure)
    }
}

#[cfg(test)]
mod tests;
