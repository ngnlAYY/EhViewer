//! What the reader screen needs of the host: the page loaders, the stored
//! settings, the images a page action writes and the reading progress.

use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_effects::request::Uri;
use ehviewer_reader::loader::{PageLoader, ReadProgress};

use super::{Failure, Work};
use crate::reader::{ReaderSettings, Setting};

/// A gallery's loader and the gallery it reads.
pub struct Opened {
    /// The loader of the gallery's pages.
    pub loader: PageLoader,
    /// The gallery.
    pub gallery: GalleryItemSummary,
}

/// An archive that needs a password.
pub trait Locked: Send + Sync {
    /// Whether the archive accepts `password`.
    fn try_password(&self, password: String) -> Work<Result<bool, Failure>>;

    /// The loader of the archive once a password was accepted.
    fn open(&self) -> Work<Result<PageLoader, Failure>>;
}

/// The result of opening an archive.
pub enum Archive {
    /// The archive is readable.
    Ready(PageLoader),
    /// The archive asks for a password.
    Locked(Arc<dyn Locked>),
}

/// What the platform's API level decides for a page's actions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Platform {
    /// Whether images are saved through scoped storage (Android 10 and
    /// later).
    pub scoped_storage: bool,
    /// Whether the application announces a copy itself (before Android 13).
    pub announces_copy: bool,
}

/// The reader screen's side of the host.
pub trait Readers: Send + Sync {
    /// Opens the pages of the gallery `gallery_id`: the downloaded archive
    /// when there is one, else the site's pages. The page `page` (from zero)
    /// is the first shown, `-1` continues where the reader stopped.
    fn open_gallery(
        &self,
        gallery_id: i64,
        token: String,
        page: i32,
    ) -> Work<Result<Opened, Failure>>;

    /// Opens the archive `source`, a file path or a content address.
    fn open_archive(&self, source: String) -> Work<Result<Archive, Failure>>;

    /// The reader's settings as they are stored now.
    fn settings(&self) -> ReaderSettings;

    /// Stores one reader setting.
    fn store(&self, setting: Setting);

    /// What the platform's API level decides for the page actions.
    fn platform(&self) -> Platform;

    /// Copies page `index` to the shared temporary directory and returns its
    /// address, or `None` when it cannot be copied.
    fn provide_image(&self, loader: PageLoader, index: usize) -> Work<Option<Uri>>;

    /// The text the user's document `document` is named by: its path where the
    /// platform has one, else its address.
    fn shown_document(&self, document: &Uri) -> String;

    /// The time in seconds since the epoch.
    fn now(&self) -> i64;

    /// Stores the reading progress of a closed loader without waiting.
    fn save_progress(&self, progress: ReadProgress);
}
