//! The summary of the newest version of a gallery, for the update dialog.

use ehviewer_data::Data;
use ehviewer_data::versions::Versions as Store;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::entry_actions::NOT_FAVORITED;
use ehviewer_domain::gallery_versions::VersionKey;
use ehviewer_domain::session::{Failure as SiteFailure, GallerySite};
use ehviewer_i18n::Str;
use ehviewer_screens::env::Failure;

use super::super::failure::failure;

/// How many versions one lookup follows.
const STEPS: usize = 4;

/// The summary of `newer`: from its cached detail page, else from the
/// metadata API at the pace of the version checks, with `posted` rendering its
/// time. When a still newer version is known by then, that one is read.
pub(super) async fn summary(
    data: &Data,
    store: &Store,
    posted: &(impl Fn(i64) -> String + Sync),
    newer: VersionKey,
) -> Result<GalleryItemSummary, Failure> {
    let site = data.settings().gallery_site_or_default();
    let mut key = newer;
    let mut seen = vec![key.gallery_id];
    loop {
        let cached = data
            .cached_detail(key.gallery_id)
            .filter(|page| page.detail.gallery_info.token == key.token);
        let summary = if let Some(page) = cached {
            page.detail.gallery_info.clone()
        } else {
            describe(data, store, site, &key, posted).await?
        };
        match store.newer(&[key.gallery_id]).remove(&key.gallery_id) {
            Some(next) if seen.len() < STEPS && !seen.contains(&next.gallery_id) => {
                seen.push(next.gallery_id);
                key = next;
            }
            _ => return Ok(summary),
        }
    }
}

/// The summary of `key` as the metadata API describes it.
async fn describe(
    data: &Data,
    store: &Store,
    site: GallerySite,
    key: &VersionKey,
    posted: &(impl Fn(i64) -> String + Sync),
) -> Result<GalleryItemSummary, Failure> {
    let unavailable = || Failure::keyed(Str::UpdateGalleryUnavailable);
    let mut galleries = [unknown(key)];
    let filled = {
        let _turn = store.turn().await;
        data.engine()
            .fill_gallery_list(site, &mut galleries, None, posted)
            .await
    };
    if let Err(error) = filled {
        // The list's reading of an answer fails as a whole for a gallery the
        // site refuses to describe, which the version answer tells apart.
        if !matches!(
            error,
            ehviewer_engine::Error::Failure(SiteFailure::Other(_))
        ) {
            return Err(failure(error));
        }
        let _turn = store.turn().await;
        let answer = data
            .engine()
            .versions(site, std::slice::from_ref(key))
            .await;
        return Err(match answer {
            Ok(answer) if answer.refused.contains(&key.gallery_id) => unavailable(),
            Ok(_) => failure(error),
            Err(error) => failure(error),
        });
    }
    let [summary] = galleries;
    if summary.page_count <= 0 {
        return Err(unavailable());
    }
    Ok(summary)
}

/// A summary of which only the key is known.
fn unknown(key: &VersionKey) -> GalleryItemSummary {
    GalleryItemSummary {
        gallery_id: key.gallery_id,
        title: String::new(),
        token: key.token.clone(),
        title_japanese: None,
        thumbnail_key: String::new(),
        category: 0,
        posted: String::new(),
        uploader: None,
        disowned: false,
        rating: -1.0,
        rated: false,
        tags: Vec::new(),
        page_count: 0,
        thumbnail_width: 0,
        thumbnail_height: 0,
        language: None,
        favorite_slot: NOT_FAVORITED,
        favorite_name: None,
        favorite_note: None,
    }
}
