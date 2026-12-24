//! Catalog operations: gallery lists, details, previews, favorites pages, the
//! metadata fill of a list and the check for newer versions.

use ehviewer_domain::contracts::{
    GalleryDetailPage, GalleryFavoritesPage, GalleryItemSummary, GalleryMetadataBatch, GalleryPage,
    GalleryPreviewPage,
};
use ehviewer_domain::gallery_enrichment::infer_language;
use ehviewer_domain::gallery_versions::{VersionAnswers, VersionKey, api_fact, detail_fact};
use ehviewer_domain::session::Failure;
use ehviewer_http::ApiRequest;
use ehviewer_net::engine_decision::{
    METADATA_ITEMS_PER_REQUEST, METADATA_REQUESTS_PER_WAVE, METADATA_WAVE_DELAY_MILLIS,
};
use ehviewer_net::exchange::Exchange;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::request::{GalleryRequest, RequestIdentity, build};
use ehviewer_net::gallery::{detail, favorite_note, favorites, list, metadata, preview};
use futures_util::future::try_join_all;
use std::time::Duration;

use crate::engine::{Engine, Rejection};
use crate::error::Error;

impl Engine {
    /// Reads the gallery list at `url`.
    ///
    /// # Errors
    /// `Failure::NoHits` and `Failure::NoWatched` for the empty results the
    /// site names, and the errors of page reads.
    pub async fn gallery_list(&self, site: GallerySite, url: &str) -> Result<GalleryPage, Error> {
        let plan = Exchange::GalleryList {
            url: url.to_owned(),
        }
        .plan(site);
        self.page(&plan, None, |text| Ok(list::parse(text)?)).await
    }

    /// Reads the detail page at `url`, with its tags, comments, previews and
    /// the site's event pane. The newer versions the page lists go to the
    /// [`VersionSink`](crate::VersionSink).
    ///
    /// # Errors
    /// `Failure::GalleryUnavailable` for a removed gallery, and the errors of
    /// page reads.
    pub async fn gallery_detail(
        &self,
        site: GallerySite,
        url: &str,
    ) -> Result<GalleryDetailPage, Error> {
        let plan = Exchange::GalleryDetail {
            url: url.to_owned(),
        }
        .plan(site);
        let page = self
            .page(&plan, None, |text| Ok(detail::parse(text)?))
            .await?;
        let detail = &page.detail;
        let fact = detail_fact(detail.gallery_info.gallery_id, &detail.newer_versions);
        self.report_versions(fact.as_slice());
        Ok(page)
    }

    /// Reads the preview page at `url`.
    ///
    /// # Errors
    /// The errors of page reads.
    pub async fn previews(
        &self,
        site: GallerySite,
        url: &str,
    ) -> Result<GalleryPreviewPage, Error> {
        let plan = Exchange::Previews {
            url: url.to_owned(),
        }
        .plan(site);
        self.page(&plan, None, |text| Ok(preview::parse(text)?))
            .await
    }

    /// Reads the favorites page at `url`.
    ///
    /// # Errors
    /// The errors of page reads.
    pub async fn favorites(
        &self,
        site: GallerySite,
        url: &str,
    ) -> Result<GalleryFavoritesPage, Error> {
        let plan = Exchange::Favorites {
            url: url.to_owned(),
        }
        .plan(site);
        self.page(&plan, None, |text| Ok(favorites::parse(text)?))
            .await
    }

    /// Reads the note of a gallery's favorite from its add-favorites popup.
    ///
    /// # Errors
    /// [`Error::ParseFailure`] when the popup has no note field, and the
    /// errors of page reads.
    pub async fn favorite_note(
        &self,
        site: GallerySite,
        gid: i64,
        token: &str,
    ) -> Result<String, Error> {
        let plan = Exchange::FavoriteNote {
            gid,
            token: token.to_owned(),
        }
        .plan(site);
        self.page(&plan, None, |text| {
            favorite_note::parse(text).map_err(|error| Rejection::Unparsed(error.to_string()))
        })
        .await
    }

    /// Fills `galleries` from the metadata API: the title, Japanese title,
    /// category, thumbnail, uploader, posted time, rating, tags and page count
    /// of each gallery the response names, and the language the new title and
    /// tags show.
    ///
    /// What the answers tell about newer versions goes to the
    /// [`VersionSink`](crate::VersionSink).
    ///
    /// The galleries go in requests of 25, five requests at once, with the
    /// planned pause between waves. `posted` renders a Unix time in seconds as
    /// the list's text. A response entry updates the first gallery with its id
    /// in its request.
    ///
    /// # Errors
    /// The first error of a request; galleries of earlier waves stay filled.
    pub async fn fill_gallery_list<F>(
        &self,
        site: GallerySite,
        galleries: &mut [GalleryItemSummary],
        referer: Option<&str>,
        posted: F,
    ) -> Result<(), Error>
    where
        F: Fn(i64) -> String + Sync,
    {
        let per_wave = METADATA_ITEMS_PER_REQUEST * METADATA_REQUESTS_PER_WAVE;
        let pause = Duration::from_millis(METADATA_WAVE_DELAY_MILLIS);
        for (index, wave) in galleries.chunks_mut(per_wave).enumerate() {
            if index != 0 {
                tokio::time::sleep(pause).await;
            }
            try_join_all(
                wave.chunks_mut(METADATA_ITEMS_PER_REQUEST)
                    .map(|batch| self.fill_batch(site, batch, referer, &posted)),
            )
            .await?;
        }
        Ok(())
    }

    async fn fill_batch<F>(
        &self,
        site: GallerySite,
        galleries: &mut [GalleryItemSummary],
        referer: Option<&str>,
        posted: &F,
    ) -> Result<(), Error>
    where
        F: Fn(i64) -> String + Sync,
    {
        let identities = galleries
            .iter()
            .map(|gallery| RequestIdentity {
                gid: gallery.gallery_id,
                token: gallery.token.clone(),
            })
            .collect();
        let batch = self
            .api(&metadata_request(site, identities, referer), None, |text| {
                Ok(metadata::parse(text)?)
            })
            .await?;
        let facts: Vec<_> = batch
            .items
            .iter()
            .filter_map(|item| api_fact(item.gallery_id, &item.current))
            .collect();
        self.report_versions(&facts);
        apply(batch, galleries, posted);
        Ok(())
    }

    /// Asks the metadata API for the newest versions of `galleries`, at most
    /// 25 of them in one request, and reports the answer to the
    /// [`VersionSink`](crate::VersionSink). No galleries send no request.
    ///
    /// # Errors
    /// `Failure::IpBanned` for an answer in plain text, as the site's ban
    /// notices are; `Failure::Other` for a document that is no metadata
    /// answer; and the errors of page reads. A gallery the site refuses is no
    /// error.
    pub async fn versions(
        &self,
        site: GallerySite,
        galleries: &[VersionKey],
    ) -> Result<VersionAnswers, Error> {
        if galleries.is_empty() {
            return Ok(VersionAnswers::default());
        }
        let identities = galleries
            .iter()
            .map(|gallery| RequestIdentity {
                gid: gallery.gallery_id,
                token: gallery.token.clone(),
            })
            .collect();
        let answers = self
            .api(&metadata_request(site, identities, None), None, |text| {
                let body = text.trim_start_matches('\u{feff}').trim_start();
                if !body.starts_with(['{', '<']) {
                    return Err(Failure::IpBanned(text.to_owned()).into());
                }
                Ok(metadata::parse_versions(text)?)
            })
            .await?;
        self.report_versions(&answers.facts);
        Ok(answers)
    }
}

fn metadata_request(
    site: GallerySite,
    identities: Vec<RequestIdentity>,
    referer: Option<&str>,
) -> ApiRequest {
    let request = GalleryRequest::Metadata {
        identities,
        referer: referer.map(str::to_owned),
    };
    ApiRequest::from(build(site, &request))
}

fn apply(
    batch: GalleryMetadataBatch,
    galleries: &mut [GalleryItemSummary],
    posted: &impl Fn(i64) -> String,
) {
    for item in batch.items {
        let Some(gallery) = galleries
            .iter_mut()
            .find(|gallery| gallery.gallery_id == item.gallery_id)
        else {
            continue;
        };
        gallery.title = item.title;
        gallery.title_japanese = Some(item.title_japanese);
        gallery.category = item.category;
        gallery.thumbnail_key = item.thumbnail_key;
        gallery.uploader = item.uploader;
        gallery.posted = posted(item.posted);
        gallery.rating = item.rating;
        gallery.tags = item.tags;
        gallery.page_count = item.page_count;
        gallery.language = infer_language(Some(&gallery.title), Some(&gallery.tags));
    }
}
