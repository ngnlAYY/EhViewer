use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::{
    GalleryCommentsPage, GalleryDetail, GalleryDetailPage, GalleryItemSummary, GalleryPreview,
    GalleryPreviewPage, GalleryRating,
};
use ehviewer_effects::request::Uri;
use ehviewer_locks::Locked;
use ehviewer_thumbnail::request::Request;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::{Queue, gallery};
use crate::env::{
    Borrowed, Details, Download, Failure, FavoriteChange, FavoriteFeed, PreviewSettings, ReadFeed,
    Work,
};

/// A detail page of gallery `gid` whose first preview page holds `previews`
/// of `total` positions.
pub(crate) fn detail_page(
    gid: i64,
    previews: Vec<GalleryPreview>,
    total: i32,
) -> GalleryDetailPage {
    GalleryDetailPage {
        detail: GalleryDetail {
            gallery_info: gallery(gid),
            api_uid: 7,
            api_key: Some("key".to_owned()),
            torrent_count: 2,
            parent: None,
            newer_versions: Vec::new(),
            visible: None,
            language: None,
            size: None,
            favorite_count: 0,
            rating_count: 10,
        },
        tag_groups: Vec::new(),
        comments: GalleryCommentsPage {
            comments: Vec::new(),
            has_more: false,
        },
        previews: GalleryPreviewPage { previews, total },
        event_html: None,
    }
}

/// `count` standalone previews from position `first`.
pub(crate) fn previews(first: i32, count: i32) -> Vec<GalleryPreview> {
    (first..first + count)
        .map(|position| GalleryPreview::v1(format!("https://t/{position}.jpg"), position, ""))
        .collect()
}

struct Feed(UnboundedReceiver<FavoriteChange>);

impl FavoriteFeed for Feed {
    fn next(&mut self) -> Borrowed<'_, Option<FavoriteChange>> {
        Box::pin(self.0.recv())
    }
}

struct Reads(UnboundedReceiver<(i64, i32)>);

impl ReadFeed for Reads {
    fn next(&mut self) -> Borrowed<'_, Option<(i64, i32)>> {
        Box::pin(self.0.recv())
    }
}

pub(crate) struct ScriptedDetails {
    pub fetches: Queue<Result<Arc<GalleryDetailPage>, Failure>>,
    pub previews: Queue<Result<GalleryPreviewPage, Failure>>,
    pub votes: Queue<Result<Arc<GalleryDetailPage>, Failure>>,
    pub rates: Queue<Result<GalleryRating, Failure>>,
    pub exports: Queue<Result<(), Failure>>,
    pub tokens: Queue<Result<String, Failure>>,
    pub cache: Mutex<HashMap<i64, Arc<GalleryDetailPage>>>,
    pub history: Mutex<Vec<i64>>,
    pub noted: Mutex<HashMap<i64, GalleryItemSummary>>,
    pub settings: Mutex<PreviewSettings>,
    pub warmed: Mutex<Vec<Request>>,
    pub cleared: Mutex<Vec<i64>>,
    pub download: Mutex<Option<Download>>,
    /// The galleries that are downloaded, when the answer depends on which
    /// is asked about.
    pub downloaded: Mutex<Option<HashSet<i64>>>,
    pub local_favorite: Mutex<bool>,
    pub links: Mutex<Vec<String>>,
    pub filters: Mutex<Vec<String>>,
    pub tag_filters: Mutex<Vec<String>>,
    pub filter_failure: Mutex<Option<Failure>>,
    pub read: Mutex<i32>,
    pub exported: Mutex<Vec<(i64, String, Uri)>>,
    pub previewed: Arc<Mutex<Vec<i32>>>,
    pub forgotten: Mutex<Vec<i64>>,
    pub signed_in: Mutex<bool>,
    pub show_comments: Mutex<bool>,
    pub default_slot: Mutex<i32>,
    pub changes: Queue<Result<bool, Failure>>,
    pub changed: Mutex<Vec<(i64, i32, String)>>,
    pub notes: Queue<Result<String, Failure>>,
    pub remove_files: Mutex<bool>,
    pub removes: Queue<Result<(), Failure>>,
    pub removed: Mutex<Vec<(i64, bool)>>,
    feeds: Mutex<Vec<UnboundedSender<FavoriteChange>>>,
    read_feeds: Mutex<Vec<UnboundedSender<(i64, i32)>>>,
}

impl Default for ScriptedDetails {
    fn default() -> Self {
        Self {
            fetches: Queue::default(),
            previews: Queue::default(),
            votes: Queue::default(),
            rates: Queue::default(),
            exports: Queue::default(),
            tokens: Queue::default(),
            cache: Mutex::default(),
            history: Mutex::default(),
            noted: Mutex::default(),
            settings: Mutex::new(PreviewSettings {
                threads: 3,
                aggressive: false,
            }),
            warmed: Mutex::default(),
            cleared: Mutex::default(),
            download: Mutex::default(),
            downloaded: Mutex::default(),
            local_favorite: Mutex::default(),
            links: Mutex::default(),
            filters: Mutex::default(),
            tag_filters: Mutex::default(),
            filter_failure: Mutex::default(),
            read: Mutex::default(),
            exported: Mutex::default(),
            previewed: Arc::default(),
            forgotten: Mutex::default(),
            signed_in: Mutex::new(true),
            show_comments: Mutex::new(true),
            default_slot: Mutex::new(-2),
            changes: Queue::default(),
            changed: Mutex::default(),
            notes: Queue::default(),
            remove_files: Mutex::default(),
            removes: Queue::default(),
            removed: Mutex::default(),
            feeds: Mutex::default(),
            read_feeds: Mutex::default(),
        }
    }
}

pub(super) fn answer<T: Send + 'static>(queue: &Queue<T>) -> Work<T> {
    let answer = queue.next();
    Box::pin(async move { answer.await.expect("an answer") })
}

impl ScriptedDetails {
    pub(crate) fn publish(&self, change: &FavoriteChange) {
        for feed in self.feeds.locked().iter() {
            let _ = feed.send(change.clone());
        }
    }

    pub(crate) fn close_favorite_feeds(&self) {
        self.feeds.locked().clear();
    }

    pub(crate) fn store_read(&self, gallery_id: i64, page: i32) {
        *self.read.locked() = page;
        for feed in self.read_feeds.locked().iter() {
            let _ = feed.send((gallery_id, page));
        }
    }
}

impl Details for ScriptedDetails {
    fn url(&self, gallery_id: i64, token: &str) -> String {
        format!("https://e-hentai.org/g/{gallery_id}/{token}/")
    }

    fn cached(&self, gallery_id: i64) -> Option<Arc<GalleryDetailPage>> {
        self.cache.locked().get(&gallery_id).cloned()
    }

    fn cache(&self, page: Arc<GalleryDetailPage>) {
        self.cache
            .locked()
            .insert(page.detail.gallery_info.gallery_id, page);
    }

    fn forget(&self, gallery_id: i64) {
        self.forgotten.locked().push(gallery_id);
        self.cache.locked().remove(&gallery_id);
    }

    fn fetch(
        &self,
        _gallery_id: i64,
        _token: String,
    ) -> Work<Result<Arc<GalleryDetailPage>, Failure>> {
        answer(&self.fetches)
    }

    fn note_listed(&self, gallery: &GalleryItemSummary) {
        self.noted
            .locked()
            .insert(gallery.gallery_id, gallery.clone());
    }

    fn listed(&self, gallery_id: i64) -> Option<GalleryItemSummary> {
        self.noted.locked().get(&gallery_id).cloned()
    }

    fn record_history(&self, gallery: GalleryItemSummary) {
        self.history.locked().push(gallery.gallery_id);
    }

    fn previews(
        &self,
        _gallery_id: i64,
        _token: String,
        page: i32,
    ) -> Work<Result<GalleryPreviewPage, Failure>> {
        let answer = answer(&self.previews);
        let previewed = Arc::clone(&self.previewed);
        Box::pin(async move {
            previewed.locked().push(page);
            answer.await
        })
    }

    fn preview_settings(&self) -> PreviewSettings {
        *self.settings.locked()
    }

    fn warm(&self, request: Request) -> Work<()> {
        self.warmed.locked().push(request);
        Box::pin(async {})
    }

    fn vote_tags(
        &self,
        _page: Arc<GalleryDetailPage>,
        _tags: String,
        _vote: i32,
    ) -> Work<Result<Arc<GalleryDetailPage>, Failure>> {
        answer(&self.votes)
    }

    fn rate(
        &self,
        _page: Arc<GalleryDetailPage>,
        _rating: f32,
    ) -> Work<Result<GalleryRating, Failure>> {
        answer(&self.rates)
    }

    fn clear_image_cache(&self, gallery: GalleryItemSummary) -> Work<()> {
        self.cleared.locked().push(gallery.gallery_id);
        Box::pin(async {})
    }

    fn download(&self, gallery_id: i64) -> Option<Download> {
        let listed = self
            .downloaded
            .locked()
            .as_ref()
            .is_none_or(|downloaded| downloaded.contains(&gallery_id));
        self.download.locked().clone().filter(|_| listed)
    }

    fn export_archive(
        &self,
        gallery: GalleryItemSummary,
        dirname: String,
        target: Uri,
    ) -> Work<Result<(), Failure>> {
        self.exported
            .locked()
            .push((gallery.gallery_id, dirname, target));
        answer(&self.exports)
    }

    fn remember_link(&self, url: &str) {
        self.links.locked().push(url.to_owned());
    }

    fn filter_uploader(&self, uploader: &str) -> Result<(), Failure> {
        self.filters.locked().push(uploader.to_owned());
        self.filter_failure.locked().clone().map_or(Ok(()), Err)
    }

    fn filter_tag(&self, tag: &str) -> Result<(), Failure> {
        self.tag_filters.locked().push(tag.to_owned());
        self.filter_failure.locked().clone().map_or(Ok(()), Err)
    }

    fn read_page(&self, _gallery_id: i64) -> i32 {
        *self.read.locked()
    }

    fn is_local_favorite(&self, _gallery_id: i64) -> bool {
        *self.local_favorite.locked()
    }

    fn favorites(&self) -> Box<dyn FavoriteFeed> {
        let (sender, receiver) = unbounded_channel();
        self.feeds.locked().push(sender);
        Box::new(Feed(receiver))
    }

    fn reads(&self) -> Box<dyn ReadFeed> {
        let (sender, receiver) = unbounded_channel();
        self.read_feeds.locked().push(sender);
        Box::new(Reads(receiver))
    }

    fn signed_in(&self) -> bool {
        *self.signed_in.locked()
    }

    fn show_comments(&self) -> bool {
        *self.show_comments.locked()
    }

    fn default_favorite_slot(&self) -> i32 {
        *self.default_slot.locked()
    }

    fn favorite_categories(&self) -> Vec<String> {
        (0..10).map(|slot| format!("Favorites {slot}")).collect()
    }

    fn change_favorite(
        &self,
        gallery: GalleryItemSummary,
        slot: i32,
        note: String,
    ) -> Work<Result<bool, Failure>> {
        self.changed.locked().push((gallery.gallery_id, slot, note));
        answer(&self.changes)
    }

    fn favorite_note(&self, _gallery_id: i64, _token: String) -> Work<Result<String, Failure>> {
        answer(&self.notes)
    }

    fn remove_files(&self) -> bool {
        *self.remove_files.locked()
    }

    fn set_remove_files(&self, remove: bool) {
        *self.remove_files.locked() = remove;
    }

    fn remove_download(&self, gallery_id: i64, files: bool) -> Work<Result<(), Failure>> {
        self.removed.locked().push((gallery_id, files));
        answer(&self.removes)
    }

    fn gallery_token(
        &self,
        _gallery_id: i64,
        _page_token: String,
        _page: i32,
    ) -> Work<Result<String, Failure>> {
        answer(&self.tokens)
    }
}
