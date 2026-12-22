//! The gallery detail screen's side of the host over the services.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::favorites::FavoriteEvents;
use ehviewer_data::session::SessionController;
use ehviewer_data::settings::TypedRead;
use ehviewer_domain::contracts::{
    GalleryDetailPage, GalleryItemSummary, GalleryPreviewPage, GalleryRating,
};
use ehviewer_domain::settings::catalog;
use ehviewer_download::archive::{Context, export_as_cbz};
use ehviewer_download::{Library, Manager};
use ehviewer_effects::port::Effects;
use ehviewer_effects::request::Uri;
use ehviewer_http::ApiKey;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::request::{Navigation, navigation_url};
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screen_rules::shell::clipboard::text_hash;
use ehviewer_screens::env::{
    Borrowed, Details, Download, Failure, FavoriteChange, FavoriteFeed, Fetched, PreviewSettings,
    ReadFeed, Work,
};
use ehviewer_spider::{Gallery, Mode, Registry};
use ehviewer_storage::lists::{Filter, FilterMode};
use ehviewer_thumbnail::loader::Thumbnails;
use ehviewer_thumbnail::request::Request;
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;

use super::blocking::offload;
use super::failure::failure;
use super::settings_read;
use crate::services::VisitLog;

#[cfg(test)]
mod tests;

/// The detail page, its previews, votes, downloads and favorites over the
/// services.
pub(super) struct Pages {
    pub data: Arc<Data>,
    pub settings: SharedPreferences,
    pub thumbnails: Thumbnails,
    pub registry: Arc<Registry>,
    pub downloads: Arc<Manager>,
    pub effects: Arc<dyn Effects>,
    pub session: Arc<SessionController>,
    /// Where the visits to galleries are recorded.
    pub visits: VisitLog,
}

impl Pages {
    fn site(&self) -> GallerySite {
        self.data.settings().gallery_site_or_default()
    }

    fn library(&self) -> &Arc<Library> {
        self.downloads.library()
    }
}

/// The favorite changes of the data services.
struct Feed(FavoriteEvents);

impl FavoriteFeed for Feed {
    fn next(&mut self) -> Borrowed<'_, Option<FavoriteChange>> {
        Box::pin(async move {
            self.0.next().await.map(|status| FavoriteChange {
                gallery_id: status.gallery_id,
                slot: status.slot,
                name: status.name,
                note: status.note,
            })
        })
    }
}

/// The reading positions of the data services.
struct Reads(broadcast::Receiver<(i64, i32)>);

impl ReadFeed for Reads {
    fn next(&mut self) -> Borrowed<'_, Option<(i64, i32)>> {
        Box::pin(async move {
            loop {
                match self.0.recv().await {
                    Ok(read) => return Some(read),
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => return None,
                }
            }
        })
    }
}

impl Details for Pages {
    fn url(&self, gallery_id: i64, token: &str) -> String {
        navigation_url(
            self.site(),
            &Navigation::Detail {
                gid: gallery_id,
                token: token.to_owned(),
                index: 0,
                all_comments: false,
            },
        )
    }

    fn cached(&self, gallery_id: i64) -> Option<Arc<GalleryDetailPage>> {
        self.data.cached_detail(gallery_id)
    }

    fn cache(&self, page: Arc<GalleryDetailPage>) {
        self.data.cache_detail(page);
    }

    fn forget(&self, gallery_id: i64) {
        self.data.forget_detail(gallery_id);
    }

    fn fetch(&self, gallery_id: i64, token: String) -> Work<Result<Fetched, Failure>> {
        let url = self.url(gallery_id, &token);
        let data = Arc::clone(&self.data);
        Box::pin(async move {
            data.gallery_detail(&url)
                .await
                .map(|load| Fetched {
                    page: Arc::new(load.page),
                    notice: load.notice,
                })
                .map_err(failure)
        })
    }

    fn record_history(&self, gallery: GalleryItemSummary) {
        self.visits.record(gallery);
    }

    fn previews(
        &self,
        gallery_id: i64,
        token: String,
        page: i32,
    ) -> Work<Result<GalleryPreviewPage, Failure>> {
        let site = self.site();
        let url = navigation_url(
            site,
            &Navigation::Detail {
                gid: gallery_id,
                token,
                index: page,
                all_comments: false,
            },
        );
        let data = Arc::clone(&self.data);
        Box::pin(async move { data.engine().previews(site, &url).await.map_err(failure) })
    }

    fn preview_settings(&self) -> PreviewSettings {
        settings_read::read(&self.settings, |preferences| {
            let threads = preferences.number(catalog::MULTI_THREAD_DOWNLOAD);
            PreviewSettings {
                threads: usize::try_from(threads).unwrap_or(0).max(1),
                aggressive: preferences.flag(catalog::PRELOAD_THUMB_AGGRESSIVELY),
            }
        })
    }

    fn warm(&self, request: Request) -> Work<()> {
        let thumbnails = self.thumbnails.clone();
        Box::pin(async move {
            let _ = thumbnails.load(&request).await;
        })
    }

    fn vote_tags(
        &self,
        page: Arc<GalleryDetailPage>,
        tags: String,
        vote: i32,
    ) -> Work<Result<Arc<GalleryDetailPage>, Failure>> {
        let site = self.site();
        let data = Arc::clone(&self.data);
        Box::pin(async move {
            let info = &page.detail.gallery_info;
            let key = ApiKey::new(
                page.detail.api_uid,
                page.detail.api_key.clone().unwrap_or_default(),
            );
            let voted = data
                .engine()
                .vote_tag(site, &key, info.gallery_id, &info.token, &tags, vote)
                .await
                .map_err(failure)?;
            let mut page = Arc::unwrap_or_clone(page);
            page.tag_groups = voted.groups;
            offload(move || {
                data.fill_detail(&mut page).map_err(failure)?;
                Ok(Arc::new(page))
            })
            .await
        })
    }

    fn rate(
        &self,
        page: Arc<GalleryDetailPage>,
        rating: f32,
    ) -> Work<Result<GalleryRating, Failure>> {
        let site = self.site();
        let data = Arc::clone(&self.data);
        Box::pin(async move {
            let info = &page.detail.gallery_info;
            let key = ApiKey::new(
                page.detail.api_uid,
                page.detail.api_key.clone().unwrap_or_default(),
            );
            data.engine()
                .rate_gallery(site, &key, info.gallery_id, &info.token, rating)
                .await
                .map_err(failure)
        })
    }

    fn clear_image_cache(&self, gallery: GalleryItemSummary) -> Work<()> {
        let registry = Arc::clone(&self.registry);
        Box::pin(async move {
            let gallery = Gallery {
                summary: gallery,
                tag_groups: None,
            };
            match registry.obtain(gallery, Mode::Read) {
                Ok(queen) => {
                    let cleared = Arc::clone(&queen);
                    let _ = super::blocking::offload(move || {
                        cleared.clear_cache();
                        Ok(())
                    })
                    .await;
                    if let Err(error) = registry.release(&queen, Mode::Read, false).await {
                        log::warn!("image cache reference: {error}");
                    }
                }
                Err(error) => log::warn!("image cache: {error}"),
            }
        })
    }

    fn download(&self, gallery_id: i64) -> Option<Download> {
        self.library().item(gallery_id).map(|item| Download {
            state: item.state,
            dirname: item.dirname,
            pages: item.gallery.pages,
        })
    }

    fn has_download(&self, gallery_id: i64) -> bool {
        self.library().has_download(gallery_id)
    }

    fn has_downloads(&self, gallery_ids: &[i64]) -> HashSet<i64> {
        self.library().has_downloads(gallery_ids)
    }

    fn export_archive(
        &self,
        gallery: GalleryItemSummary,
        dirname: String,
        target: Uri,
    ) -> Work<Result<(), Failure>> {
        let data = Arc::clone(&self.data);
        let library = Arc::clone(self.library());
        let effects = Arc::clone(&self.effects);
        let site = self.site();
        Box::pin(async move {
            // The archive's pages are read and written synchronously.
            let handle = tokio::runtime::Handle::current();
            offload(move || {
                let write = || {
                    let directory = library
                        .location()
                        .directory(&dirname, false)
                        .map_err(failure)?
                        .ok_or_else(|| Failure::new("the download directory is missing"))?;
                    let mut file = effects.open_for_write(&target).map_err(failure)?;
                    let mut gallery = Gallery {
                        summary: gallery,
                        tag_groups: None,
                    };
                    let context = Context {
                        engine: data.engine(),
                        site,
                        downloads: library.as_ref(),
                    };
                    handle
                        .block_on(export_as_cbz(context, &directory, &mut gallery, &mut file))
                        .map_err(failure)
                };
                let written = write();
                // Here, so that no partial archive stays when the screen has
                // gone while the export ran.
                if written.is_err()
                    && let Err(error) = effects.delete_document(&target)
                {
                    log::warn!("document not removed: {error}");
                }
                written
            })
            .await
        })
    }

    fn signed_in(&self) -> bool {
        self.session.store().has_auth_cookies()
    }

    fn show_comments(&self) -> bool {
        settings_read::read(&self.settings, |preferences| {
            preferences.flag(catalog::SHOW_COMMENTS)
        })
    }

    fn default_favorite_slot(&self) -> i32 {
        settings_read::read(&self.settings, |preferences| {
            preferences.number(catalog::DEFAULT_FAVORITE_SLOT)
        })
    }

    fn favorite_categories(&self) -> Vec<String> {
        self.data
            .settings()
            .favorite_categories()
            .unwrap_or_else(|error| {
                log::error!("favorite categories: {error}");
                Vec::new()
            })
    }

    fn change_favorite(
        &self,
        mut gallery: GalleryItemSummary,
        slot: i32,
        note: String,
    ) -> Work<Result<bool, Failure>> {
        let data = Arc::clone(&self.data);
        Box::pin(async move {
            data.modify_favorite(&mut gallery, slot, &note)
                .await
                .map_err(failure)
        })
    }

    fn favorite_note(&self, gallery_id: i64, token: String) -> Work<Result<String, Failure>> {
        let site = self.site();
        let data = Arc::clone(&self.data);
        Box::pin(async move {
            data.engine()
                .favorite_note(site, gallery_id, &token)
                .await
                .map_err(failure)
        })
    }

    fn remove_files(&self) -> bool {
        settings_read::read(&self.settings, |preferences| {
            preferences.flag(catalog::REMOVE_IMAGE_FILES)
        })
    }

    fn set_remove_files(&self, remove: bool) {
        settings_read::write_value(
            &self.settings,
            catalog::REMOVE_IMAGE_FILES.key,
            Some(Value::Boolean(remove)),
        );
    }

    fn remove_download(&self, gallery_id: i64, files: bool) -> Work<Result<(), Failure>> {
        let downloads = Arc::clone(&self.downloads);
        Box::pin(async move {
            downloads
                .delete_download(gallery_id, files)
                .await
                .map_err(failure)
        })
    }

    fn remember_link(&self, url: &str) {
        settings_read::write_value(
            &self.settings,
            catalog::CLIPBOARD_TEXT_HASH_CODE.key,
            Some(Value::Integer(text_hash(url))),
        );
    }

    fn filter_uploader(&self, uploader: &str) -> Result<(), Failure> {
        self.data
            .add_filter(&Filter {
                mode: FilterMode::Uploader,
                text: uploader.to_owned(),
                enable: true,
                id: None,
            })
            .map(|_| ())
            .map_err(failure)
    }

    fn filter_tag(&self, tag: &str) -> Result<(), Failure> {
        self.data
            .add_filter(&Filter {
                mode: FilterMode::Tag,
                text: tag.to_owned(),
                enable: true,
                id: None,
            })
            .map(|_| ())
            .map_err(failure)
    }

    fn read_page(&self, gallery_id: i64) -> i32 {
        self.data.read_page(gallery_id).unwrap_or_else(|error| {
            log::error!("reading progress: {error}");
            0
        })
    }

    fn read_pages(&self, gallery_ids: &[i64]) -> HashMap<i64, i32> {
        self.data.read_pages(gallery_ids).unwrap_or_else(|error| {
            log::error!("reading batch progress: {error}");
            HashMap::new()
        })
    }

    fn is_local_favorite(&self, gallery_id: i64) -> bool {
        self.data
            .is_local_favorite(gallery_id)
            .unwrap_or_else(|error| {
                log::error!("local favorite: {error}");
                false
            })
    }

    fn favorites(&self) -> Box<dyn FavoriteFeed> {
        Box::new(Feed(self.data.favorite_events()))
    }

    fn reads(&self) -> Box<dyn ReadFeed> {
        Box::new(Reads(self.data.read_events()))
    }

    fn gallery_token(
        &self,
        gallery_id: i64,
        page_token: String,
        page: i32,
    ) -> Work<Result<String, Failure>> {
        let site = self.site();
        let data = Arc::clone(&self.data);
        Box::pin(async move {
            data.engine()
                .gallery_token(site, gallery_id, &page_token, page)
                .await
                .map_err(failure)
        })
    }
}
