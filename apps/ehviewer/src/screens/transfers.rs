//! The torrent and archive lists' side of the host over the services.

use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_domain::contracts::{ArchiveListPage, ArchiveOption};
use ehviewer_domain::settings::catalog;
use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::{Failure, Torrents, Transfers, Work};

const SHOW_JPN_TITLE: &str = catalog::SHOW_JPN_TITLE.key;

/// The torrents and archives of a gallery over the data services.
pub(super) struct Offers {
    pub data: Arc<Data>,
    pub settings: SharedPreferences,
}

fn failure(error: impl std::fmt::Display) -> Failure {
    Failure::new(error.to_string())
}

impl Offers {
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
        self.settings
            .read()
            .ok()
            .and_then(|preferences| match preferences.get(SHOW_JPN_TITLE) {
                Some(Value::Boolean(shown)) => Some(*shown),
                _ => None,
            })
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests;
