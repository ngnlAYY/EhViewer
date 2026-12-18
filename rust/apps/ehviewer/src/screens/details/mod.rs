//! The gallery detail screen's side of the host over the services.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::favorites::FavoriteEvents;
use ehviewer_data::session::SessionController;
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
use ehviewer_preferences::preferences::Preferences;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screen_rules::shell::clipboard::text_hash;
use ehviewer_screens::env::{
    Borrowed, Details, Download, Failure, FavoriteChange, FavoriteFeed, Fetched, PreviewSettings,
    Work,
};
use ehviewer_spider::{Gallery, Mode, Registry};
use ehviewer_storage::lists::{Filter, FilterMode};
use ehviewer_thumbnail::loader::Thumbnails;
use ehviewer_thumbnail::request::Request;

use super::blocking::offload;
use super::failure::failure;

const MULTI_THREAD_DOWNLOAD: &str = catalog::MULTI_THREAD_DOWNLOAD.key;
const PRELOAD_THUMB_AGGRESSIVELY: &str = catalog::PRELOAD_THUMB_AGGRESSIVELY.key;
const CLIPBOARD_TEXT_HASH_CODE: &str = catalog::CLIPBOARD_TEXT_HASH_CODE.key;
const SHOW_COMMENTS: &str = catalog::SHOW_COMMENTS.key;
const DEFAULT_FAVORITE_SLOT: &str = catalog::DEFAULT_FAVORITE_SLOT.key;
const REMOVE_IMAGE_FILES: &str = catalog::REMOVE_IMAGE_FILES.key;
/// The favorite slot that asks where to put a gallery.
const ASK_SLOT: i32 = -2;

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
}

impl Pages {
    fn read<T>(&self, pick: impl FnOnce(&Preferences) -> Option<T>) -> Option<T> {
        super::settings_read::read_option(&self.settings, pick)
    }

    fn site(&self) -> GallerySite {
        self.data
            .settings()
            .gallery_site()
            .unwrap_or(GallerySite::Public)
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

    fn cached(&self, gallery_id: i64) -> Option<GalleryDetailPage> {
        self.data.cached_detail(gallery_id)
    }

    fn cache(&self, page: GalleryDetailPage) {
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
                    page: load.page,
                    notice: load.notice,
                })
                .map_err(failure)
        })
    }

    fn record_history(&self, gallery: GalleryItemSummary) {
        if let Err(error) = self.data.record_history(&gallery) {
            log::error!("history: {error}");
        }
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
        PreviewSettings {
            threads: self
                .read(|preferences| match preferences.get(MULTI_THREAD_DOWNLOAD) {
                    Some(Value::Integer(threads)) => Some(*threads),
                    _ => None,
                })
                .map_or(3, |threads| usize::try_from(threads).unwrap_or(0).max(1)),
            aggressive: self
                .read(
                    |preferences| match preferences.get(PRELOAD_THUMB_AGGRESSIVELY) {
                        Some(Value::Boolean(aggressive)) => Some(*aggressive),
                        _ => None,
                    },
                )
                .unwrap_or(false),
        }
    }

    fn warm(&self, request: Request) -> Work<()> {
        let thumbnails = self.thumbnails.clone();
        Box::pin(async move {
            let _ = thumbnails.load(&request).await;
        })
    }

    fn vote_tags(
        &self,
        mut page: GalleryDetailPage,
        tags: String,
        vote: i32,
    ) -> Work<Result<GalleryDetailPage, Failure>> {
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
            page.tag_groups = voted.groups;
            offload(move || {
                data.fill_detail(&mut page).map_err(failure)?;
                Ok(page)
            })
            .await
        })
    }

    fn rate(&self, page: GalleryDetailPage, rating: f32) -> Work<Result<GalleryRating, Failure>> {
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
                    .block_on(export_as_cbz(
                        context,
                        directory.as_ref(),
                        &mut gallery,
                        &mut file,
                    ))
                    .map_err(failure)
            })
            .await
        })
    }

    fn delete_document(&self, target: &Uri) {
        if let Err(error) = self.effects.delete_document(target) {
            log::warn!("document not removed: {error}");
        }
    }

    fn signed_in(&self) -> bool {
        self.session
            .store()
            .snapshot()
            .is_ok_and(|snapshot| snapshot.has_auth_cookies)
    }

    fn show_comments(&self) -> bool {
        self.read(|preferences| match preferences.get(SHOW_COMMENTS) {
            Some(Value::Boolean(shown)) => Some(*shown),
            _ => None,
        })
        .unwrap_or(true)
    }

    fn default_favorite_slot(&self) -> i32 {
        self.read(|preferences| match preferences.get(DEFAULT_FAVORITE_SLOT) {
            Some(Value::Integer(slot)) => Some(*slot),
            _ => None,
        })
        .unwrap_or(ASK_SLOT)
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
        self.read(|preferences| match preferences.get(REMOVE_IMAGE_FILES) {
            Some(Value::Boolean(remove)) => Some(*remove),
            _ => None,
        })
        .unwrap_or(true)
    }

    fn set_remove_files(&self, remove: bool) {
        let stored = self.settings.change(|preferences| {
            preferences.set(REMOVE_IMAGE_FILES.to_owned(), Value::Boolean(remove));
        });
        if let Err(error) = stored {
            log::error!("setting {REMOVE_IMAGE_FILES}: {error}");
        }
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
        let stored = self.settings.change(|preferences| {
            preferences.set(
                CLIPBOARD_TEXT_HASH_CODE.to_owned(),
                Value::Integer(text_hash(url)),
            );
        });
        if let Err(error) = stored {
            log::error!("setting {CLIPBOARD_TEXT_HASH_CODE}: {error}");
        }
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

    fn favorites(&self) -> Box<dyn FavoriteFeed> {
        Box::new(Feed(self.data.favorite_events()))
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
