//! The torrent and archive lists' side of the host over the services.

use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_domain::comic_info::{ComicInfoTag, ComicInfoTagGroup, ComicInfoTagPower};
use ehviewer_domain::contracts::{
    ArchiveListPage, ArchiveOption, GalleryItemSummary, GalleryTagGroup, GalleryTagPower,
};
use ehviewer_domain::settings::catalog;
use ehviewer_download::Library;
use ehviewer_download::archive::write_comic_info;
use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::{Failure, Torrents, Transfers, Work};
use ehviewer_spider::Gallery;

const SHOW_JPN_TITLE: &str = catalog::SHOW_JPN_TITLE.key;
const ARCHIVE_METADATA: &str = catalog::ARCHIVE_METADATA.key;

/// The torrents and archives of a gallery over the data services.
pub(super) struct Offers {
    pub data: Arc<Data>,
    pub settings: SharedPreferences,
    pub library: Arc<Library>,
}

fn failure(error: impl std::fmt::Display) -> Failure {
    Failure::new(error.to_string())
}

fn comic_groups(groups: Vec<GalleryTagGroup>) -> Vec<ComicInfoTagGroup> {
    groups
        .into_iter()
        .map(|group| ComicInfoTagGroup {
            namespace: group.namespace,
            tags: group
                .tags
                .into_iter()
                .map(|tag| ComicInfoTag {
                    text: tag.text,
                    power: match tag.power {
                        GalleryTagPower::Solid => ComicInfoTagPower::Solid,
                        GalleryTagPower::Active => ComicInfoTagPower::Active,
                        GalleryTagPower::Weak => ComicInfoTagPower::Weak,
                    },
                })
                .collect(),
        })
        .collect()
}

impl Offers {
    fn read_boolean(&self, key: &str) -> Option<bool> {
        self.settings
            .read()
            .ok()
            .and_then(|preferences| match preferences.get(key) {
                Some(Value::Boolean(shown)) => Some(*shown),
                _ => None,
            })
    }

    fn site(&self) -> GallerySite {
        self.data
            .settings()
            .gallery_site()
            .unwrap_or(GallerySite::Public)
    }
}

impl Transfers for Offers {
    fn torrents(&self, gallery_id: i64, token: String) -> Work<Result<Torrents, Failure>> {
        let site = self.site();
        let data = Arc::clone(&self.data);
        Box::pin(async move {
            let keyed = Arc::clone(&data);
            let key = tokio::spawn(async move { keyed.engine().torrent_key().await });
            let page = data
                .engine()
                .torrent_list(site, gallery_id, &token)
                .await
                .map_err(failure)?;
            Ok(Torrents {
                torrents: page.torrents,
                key: key.await.map_err(failure)?.map_err(failure)?,
            })
        })
    }

    fn archives(&self, gallery_id: i64, token: String) -> Work<Result<ArchiveListPage, Failure>> {
        let site = self.site();
        let data = Arc::clone(&self.data);
        Box::pin(async move {
            data.engine()
                .archive_list(site, gallery_id, &token)
                .await
                .map_err(failure)
        })
    }

    fn request_archive(
        &self,
        gallery_id: i64,
        token: String,
        option: ArchiveOption,
    ) -> Work<Result<Option<String>, Failure>> {
        let site = self.site();
        let data = Arc::clone(&self.data);
        Box::pin(async move {
            data.engine()
                .archive_download(site, gallery_id, &token, &option.resolution, option.is_hath)
                .await
                .map_err(failure)
        })
    }

    fn prefers_japanese_title(&self) -> bool {
        self.read_boolean(SHOW_JPN_TITLE).unwrap_or(false)
    }

    fn archive_metadata(&self) -> bool {
        self.read_boolean(ARCHIVE_METADATA).unwrap_or(true)
    }

    fn write_archive_metadata(
        &self,
        gallery: GalleryItemSummary,
        tag_groups: Vec<GalleryTagGroup>,
    ) -> Work<Result<(), Failure>> {
        let site = self.site();
        let library = Arc::clone(&self.library);
        Box::pin(async move {
            let gallery = Gallery {
                summary: gallery,
                tag_groups: Some(comic_groups(tag_groups)),
            };
            tokio::task::spawn_blocking(move || {
                write_comic_info(library.as_ref(), site, &gallery).map_err(failure)
            })
            .await
            .map_err(failure)?
        })
    }
}

#[cfg(test)]
mod tests;
