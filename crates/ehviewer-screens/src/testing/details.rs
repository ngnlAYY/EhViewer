//! The detail screen's side of the host over memory.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::{
    GalleryCommentsPage, GalleryDetail, GalleryDetailPage, GalleryItemSummary, GalleryPreview,
    GalleryPreviewPage, GalleryRating,
};
use ehviewer_effects::request::Uri;
use ehviewer_thumbnail::request::Request;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::{Queue, gallery, lock};
use crate::env::{
    Borrowed, Details, Download, Failure, FavoriteChange, FavoriteFeed, Fetched, PreviewSettings,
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

/// The detail screen's host: the answers a test releases one by one and the
/// calls it records.
pub(crate) struct ScriptedDetails {
    pub fetches: Queue<Result<Fetched, Failure>>,
    pub previews: Queue<Result<GalleryPreviewPage, Failure>>,
    pub votes: Queue<Result<GalleryDetailPage, Failure>>,
    pub rates: Queue<Result<GalleryRating, Failure>>,
    pub exports: Queue<Result<(), Failure>>,
    pub starts: Queue<Result<(), Failure>>,
    pub tokens: Queue<Result<String, Failure>>,
    pub cache: Mutex<HashMap<i64, GalleryDetailPage>>,
    pub history: Mutex<Vec<i64>>,
    pub settings: Mutex<PreviewSettings>,
    pub warmed: Mutex<Vec<Request>>,
    pub cleared: Mutex<Vec<i64>>,
    pub download: Mutex<Option<Download>>,
    pub deleted: Mutex<Vec<Uri>>,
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
}

impl Default for ScriptedDetails {
    fn default() -> Self {
        Self {
            fetches: Queue::default(),
            previews: Queue::default(),
            votes: Queue::default(),
            rates: Queue::default(),
            exports: Queue::default(),
            starts: Queue::default(),
            tokens: Queue::default(),
            cache: Mutex::default(),
            history: Mutex::default(),
            settings: Mutex::new(PreviewSettings {
                threads: 3,
                aggressive: false,
            }),
            warmed: Mutex::default(),
            cleared: Mutex::default(),
            download: Mutex::default(),
            deleted: Mutex::default(),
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
        }
    }
}

pub(super) fn answer<T: Send + 'static>(queue: &Queue<T>) -> Work<T> {
    let answer = queue.next();
    Box::pin(async move { answer.await.expect("an answer") })
}

impl ScriptedDetails {
    /// Publishes a favorite change to every subscriber.
    pub(crate) fn publish(&self, change: &FavoriteChange) {
        for feed in lock(&self.feeds).iter() {
            let _ = feed.send(change.clone());
        }
    }
}

impl Details for ScriptedDetails {
    fn url(&self, gallery_id: i64, token: &str) -> String {
        format!("https://e-hentai.org/g/{gallery_id}/{token}/")
    }

    fn cached(&self, gallery_id: i64) -> Option<GalleryDetailPage> {
        lock(&self.cache).get(&gallery_id).cloned()
    }

    fn cache(&self, page: GalleryDetailPage) {
        lock(&self.cache).insert(page.detail.gallery_info.gallery_id, page);
    }

    fn forget(&self, gallery_id: i64) {
        lock(&self.forgotten).push(gallery_id);
        lock(&self.cache).remove(&gallery_id);
    }

    fn fetch(&self, _gallery_id: i64, _token: String) -> Work<Result<Fetched, Failure>> {
        answer(&self.fetches)
    }

    fn record_history(&self, gallery: GalleryItemSummary) {
        lock(&self.history).push(gallery.gallery_id);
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
            lock(&previewed).push(page);
            answer.await
        })
    }

    fn preview_settings(&self) -> PreviewSettings {
        *lock(&self.settings)
    }

    fn warm(&self, request: Request) -> Work<()> {
        lock(&self.warmed).push(request);
        Box::pin(async {})
    }

    fn vote_tags(
        &self,
        _page: GalleryDetailPage,
        _tags: String,
        _vote: i32,
    ) -> Work<Result<GalleryDetailPage, Failure>> {
        answer(&self.votes)
    }

    fn rate(&self, _page: GalleryDetailPage, _rating: f32) -> Work<Result<GalleryRating, Failure>> {
        answer(&self.rates)
    }

    fn clear_image_cache(&self, gallery: GalleryItemSummary) -> Work<()> {
        lock(&self.cleared).push(gallery.gallery_id);
        Box::pin(async {})
    }

    fn download(&self, _gallery_id: i64) -> Option<Download> {
        lock(&self.download).clone()
    }

    fn start_download(&self, _gallery: GalleryItemSummary) -> Work<Result<(), Failure>> {
        answer(&self.starts)
    }

    fn export_archive(
        &self,
        gallery: GalleryItemSummary,
        dirname: String,
        target: Uri,
    ) -> Work<Result<(), Failure>> {
        lock(&self.exported).push((gallery.gallery_id, dirname, target));
        answer(&self.exports)
    }

    fn delete_document(&self, target: &Uri) {
        lock(&self.deleted).push(target.clone());
    }

    fn remember_link(&self, url: &str) {
        lock(&self.links).push(url.to_owned());
    }

    fn filter_uploader(&self, uploader: &str) -> Result<(), Failure> {
        lock(&self.filters).push(uploader.to_owned());
        lock(&self.filter_failure).clone().map_or(Ok(()), Err)
    }

    fn filter_tag(&self, tag: &str) -> Result<(), Failure> {
        lock(&self.tag_filters).push(tag.to_owned());
        lock(&self.filter_failure).clone().map_or(Ok(()), Err)
    }

    fn read_page(&self, _gallery_id: i64) -> i32 {
        *lock(&self.read)
    }

    fn favorites(&self) -> Box<dyn FavoriteFeed> {
        let (sender, receiver) = unbounded_channel();
        lock(&self.feeds).push(sender);
        Box::new(Feed(receiver))
    }

    fn signed_in(&self) -> bool {
        *lock(&self.signed_in)
    }

    fn show_comments(&self) -> bool {
        *lock(&self.show_comments)
    }

    fn default_favorite_slot(&self) -> i32 {
        *lock(&self.default_slot)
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
        lock(&self.changed).push((gallery.gallery_id, slot, note));
        answer(&self.changes)
    }

    fn favorite_note(&self, _gallery_id: i64, _token: String) -> Work<Result<String, Failure>> {
        answer(&self.notes)
    }

    fn remove_files(&self) -> bool {
        *lock(&self.remove_files)
    }

    fn set_remove_files(&self, remove: bool) {
        *lock(&self.remove_files) = remove;
    }

    fn remove_download(&self, gallery_id: i64, files: bool) -> Work<Result<(), Failure>> {
        lock(&self.removed).push((gallery_id, files));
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
