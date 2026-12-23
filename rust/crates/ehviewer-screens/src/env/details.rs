//! What the gallery detail and progress screens need of the host: the detail
//! page and its cache, the previews, the votes and ratings, the downloads and
//! the favorite changes.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use ehviewer_domain::contracts::{
    GalleryDetailPage, GalleryItemSummary, GalleryPreviewPage, GalleryRating,
};
use ehviewer_domain::download::DownloadState;
use ehviewer_effects::request::Uri;
use ehviewer_thumbnail::request::Request;

use super::{Failure, Work};

/// A future that borrows the value that makes it.
pub type Borrowed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A detail page the site answered.
#[derive(Clone, Debug, PartialEq)]
pub struct Fetched {
    /// The page, prepared for the lists and the database, its comments
    /// filtered.
    pub page: Arc<GalleryDetailPage>,
}

/// The settings the previews read, as they are stored now.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreviewSettings {
    /// How many preview pages load at once.
    pub threads: usize,
    /// Whether every loaded preview is also stored in the disk cache.
    pub aggressive: bool,
}

/// What the download list knows of a gallery.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Download {
    /// The state of the download.
    pub state: DownloadState,
    /// The name of its directory, once it is chosen.
    pub dirname: Option<String>,
    /// The pages the download stored.
    pub pages: i32,
}

/// A change of a gallery's favorite status.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FavoriteChange {
    /// The gallery.
    pub gallery_id: i64,
    /// The favorite slot: `-2` none, `-1` local, `0..=9` a cloud category.
    pub slot: i32,
    /// The name of the cloud category.
    pub name: Option<String>,
    /// The note of the cloud favorite.
    pub note: Option<String>,
}

/// The favorite changes published after a subscription.
pub trait FavoriteFeed: Send {
    /// The next change, waiting for it; `None` once no change can come.
    fn next(&mut self) -> Borrowed<'_, Option<FavoriteChange>>;
}

/// The reading positions stored after a subscription.
pub trait ReadFeed: Send {
    /// The next `(gallery, page)`, waiting for it; `None` once no position can
    /// come.
    fn next(&mut self) -> Borrowed<'_, Option<(i64, i32)>>;
}

/// The detail screen's side of the host.
pub trait Details: Send + Sync {
    /// The link of the gallery's detail page on the stored site.
    fn url(&self, gallery_id: i64, token: &str) -> String;

    /// The cached page of a gallery.
    fn cached(&self, gallery_id: i64) -> Option<Arc<GalleryDetailPage>>;

    /// Caches a page under its gallery.
    fn cache(&self, page: Arc<GalleryDetailPage>);

    /// Forgets the cached page of a gallery.
    fn forget(&self, gallery_id: i64);

    /// Reads the gallery's detail page from the site.
    fn fetch(&self, gallery_id: i64, token: String) -> Work<Result<Fetched, Failure>>;

    /// Keeps the summary a list holds of a gallery for the detail screen it
    /// is about to open.
    fn note_listed(&self, gallery: &GalleryItemSummary);

    /// The summary last kept of the gallery, when the host still holds one.
    fn listed(&self, gallery_id: i64) -> Option<GalleryItemSummary>;

    /// Records a visit to the gallery in the history.
    fn record_history(&self, gallery: GalleryItemSummary);

    /// Reads the preview page `page` of the gallery.
    fn previews(
        &self,
        gallery_id: i64,
        token: String,
        page: i32,
    ) -> Work<Result<GalleryPreviewPage, Failure>>;

    /// The preview settings as they are stored now.
    fn preview_settings(&self) -> PreviewSettings;

    /// Loads `request` into the caches the request names.
    fn warm(&self, request: Request) -> Work<()>;

    /// Votes the comma-separated `tags` of the page's gallery (`1` up, `-1`
    /// down, `0` withdraws) and returns the page with the tags the site
    /// answered.
    fn vote_tags(
        &self,
        page: Arc<GalleryDetailPage>,
        tags: String,
        vote: i32,
    ) -> Work<Result<Arc<GalleryDetailPage>, Failure>>;

    /// Rates the page's gallery with `rating` stars.
    fn rate(
        &self,
        page: Arc<GalleryDetailPage>,
        rating: f32,
    ) -> Work<Result<GalleryRating, Failure>>;

    /// Clears the gallery's cached images.
    fn clear_image_cache(&self, gallery: GalleryItemSummary) -> Work<()>;

    /// The gallery's download, when it has one.
    fn download(&self, gallery_id: i64) -> Option<Download>;

    /// Whether `gallery_id` is in the download list with a valid state.
    fn has_download(&self, gallery_id: i64) -> bool {
        self.download(gallery_id).is_some_and(|download| {
            download.state != ehviewer_domain::download::DownloadState::Invalid
        })
    }

    /// Which of `gallery_ids` are in the download list with a valid state.
    fn has_downloads(&self, gallery_ids: &[i64]) -> HashSet<i64> {
        gallery_ids
            .iter()
            .copied()
            .filter(|&gid| self.has_download(gid))
            .collect()
    }

    /// Writes the gallery's downloaded pages in `dirname` as an archive to the
    /// document `target`. A failed export removes the document, also when
    /// nothing waits for the result any more.
    fn export_archive(
        &self,
        gallery: GalleryItemSummary,
        dirname: String,
        target: Uri,
    ) -> Work<Result<(), Failure>>;

    /// Remembers a link the application shared, so the clipboard check does
    /// not offer it back.
    fn remember_link(&self, url: &str);

    /// Stores a filter that hides the uploader's galleries.
    ///
    /// # Errors
    /// [`Failure`] when the filter cannot be stored.
    fn filter_uploader(&self, uploader: &str) -> Result<(), Failure>;

    /// Stores a filter that hides the galleries with the tag `namespace:text`.
    ///
    /// # Errors
    /// [`Failure`] when the filter cannot be stored.
    fn filter_tag(&self, tag: &str) -> Result<(), Failure>;

    /// The page the reader stopped at in the gallery; `0` when it was not
    /// read.
    fn read_page(&self, gallery_id: i64) -> i32;

    /// The saved pages of `gallery_ids`; absent galleries have no entry.
    fn read_pages(&self, gallery_ids: &[i64]) -> HashMap<i64, i32> {
        gallery_ids
            .iter()
            .filter_map(|&gid| {
                let page = self.read_page(gid);
                (page > 0).then_some((gid, page))
            })
            .collect()
    }

    /// Whether the gallery is among the local favorites, which it can be
    /// beside a cloud slot.
    fn is_local_favorite(&self, gallery_id: i64) -> bool;

    /// The favorite changes from now on.
    fn favorites(&self) -> Box<dyn FavoriteFeed>;

    /// The reading positions stored from now on.
    fn reads(&self) -> Box<dyn ReadFeed>;

    /// Whether an account is signed in; a guest is not.
    fn signed_in(&self) -> bool;

    /// Whether the detail screen shows the comments.
    fn show_comments(&self) -> bool;

    /// The favorite slot the user always picks (`0..=9`, `-1` local), or `-2`
    /// to be asked.
    fn default_favorite_slot(&self) -> i32;

    /// The names of the ten favorite categories.
    fn favorite_categories(&self) -> Vec<String>;

    /// Moves the gallery to the favorite slot `slot` (`-2` none, `-1` local,
    /// `0..=9` a cloud category) with the note; the change is published to the
    /// [`favorites`](Self::favorites) feed. Returns whether the gallery counts as
    /// added afterwards.
    fn change_favorite(
        &self,
        gallery: GalleryItemSummary,
        slot: i32,
        note: String,
    ) -> Work<Result<bool, Failure>>;

    /// The note of the gallery's cloud favorite.
    fn favorite_note(&self, gallery_id: i64, token: String) -> Work<Result<String, Failure>>;

    /// Whether removing a download also deletes its files, as last chosen.
    fn remove_files(&self) -> bool;

    /// Remembers whether removing a download deletes its files.
    fn set_remove_files(&self, remove: bool);

    /// Removes the gallery's download, with its files when `files` is set.
    fn remove_download(&self, gallery_id: i64, files: bool) -> Work<Result<(), Failure>>;

    /// The gallery token of page `page` (from zero) given its page token.
    fn gallery_token(
        &self,
        gallery_id: i64,
        page_token: String,
        page: i32,
    ) -> Work<Result<String, Failure>>;
}
