//! Feedback on a gallery: comments, ratings and votes.

use ehviewer_domain::contracts::{
    GalleryCommentVote, GalleryCommentsPage, GalleryRating, GalleryTags,
};
use ehviewer_http::{ApiKey, ApiRequest};
use ehviewer_net::exchange::Exchange;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::request::{GalleryRequest, GalleryRequestPlan, build, comment_post};
use ehviewer_net::gallery::{comment_vote, comments, rate, tag_vote};
use url::Url;

use crate::engine::Engine;
use crate::error::Error;

impl Engine {
    /// Posts a comment on the gallery at `url`, or edits the comment
    /// `comment_id`, and returns the comments the site shows afterwards.
    ///
    /// The post's redirect is not followed by the transport; the engine reads
    /// the page the response's `Location` names, or else the gallery page.
    ///
    /// # Errors
    /// The errors of the post, which counts as taken for a 2xx or redirect
    /// status only, and of page reads.
    pub async fn comment_gallery(
        &self,
        site: GallerySite,
        url: &str,
        comment: &str,
        comment_id: Option<i64>,
    ) -> Result<GalleryCommentsPage, Error> {
        let post = comment_post(site, url, comment, comment_id);
        let response = self.transport().send(&post, None).await?;
        let taken = response.is_success() || (300..400).contains(&response.status);
        self.require_status(&response, taken)?;
        // A `Location` may be relative to the posted URL.
        let location = response
            .headers
            .get("Location")
            .and_then(|location| Url::parse(url).and_then(|base| base.join(&location)).ok());
        let read = Exchange::CommentResult {
            url: url.to_owned(),
            location: location.map(String::from),
        }
        .plan(site);
        self.page(&read, None, |text| Ok(comments::parse(text)?))
            .await
    }

    /// Rates a gallery; `rating` is in stars, in half steps.
    ///
    /// # Errors
    /// The errors of API reads.
    pub async fn rate_gallery(
        &self,
        site: GallerySite,
        key: &ApiKey,
        gid: i64,
        token: &str,
        rating: f32,
    ) -> Result<GalleryRating, Error> {
        let plan = build(
            site,
            &GalleryRequest::Rate {
                gid,
                token: token.to_owned(),
                rating,
            },
        );
        self.signed(plan, key, |text| Ok(rate::parse(text)?)).await
    }

    /// Votes on a comment: `vote` is `1` for up, `-1` for down and `0` to
    /// withdraw.
    ///
    /// # Errors
    /// The errors of API reads.
    pub async fn vote_comment(
        &self,
        site: GallerySite,
        key: &ApiKey,
        gid: i64,
        token: &str,
        comment_id: i64,
        vote: i32,
    ) -> Result<GalleryCommentVote, Error> {
        let plan = build(
            site,
            &GalleryRequest::VoteComment {
                gid,
                token: token.to_owned(),
                comment_id,
                vote,
            },
        );
        self.signed(plan, key, |text| Ok(comment_vote::parse(text)?))
            .await
    }

    /// Votes on the tag `tags`: `vote` is `1` for up and `-1` for down.
    /// Returns the tags the site shows afterwards.
    ///
    /// # Errors
    /// The site's message when it rejects the vote, and the errors of API
    /// reads.
    pub async fn vote_tag(
        &self,
        site: GallerySite,
        key: &ApiKey,
        gid: i64,
        token: &str,
        tags: &str,
        vote: i32,
    ) -> Result<GalleryTags, Error> {
        let plan = build(
            site,
            &GalleryRequest::VoteTag {
                gid,
                token: token.to_owned(),
                tags: tags.to_owned(),
                vote,
            },
        );
        self.signed(plan, key, |text| Ok(tag_vote::parse(text)?))
            .await
    }

    async fn signed<T>(
        &self,
        plan: GalleryRequestPlan,
        key: &ApiKey,
        parse: impl FnOnce(&str) -> crate::engine::Parsed<T>,
    ) -> Result<T, Error> {
        self.api(&ApiRequest::from(plan), Some(key), parse).await
    }
}
