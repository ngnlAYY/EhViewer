//! One download: the gallery, where it is stored, its state and its progress.

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::download::DownloadState;
use ehviewer_domain::download::progress::DownloadProgressSnapshot;
use ehviewer_domain::download_catalog::DownloadCatalogEntry;
use ehviewer_storage::downloads::{Download, DownloadInfo};
use ehviewer_storage::library::Gallery;

/// One entry of the download list.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The stored gallery row.
    pub gallery: Gallery,
    /// The name of the download directory, once it is chosen.
    pub dirname: Option<String>,
    /// The artists of the gallery, from its `ComicInfo.xml`.
    pub artists: Vec<String>,
    /// The lifecycle state.
    pub state: DownloadState,
    /// When the download was added, in epoch milliseconds.
    pub time: i64,
    /// The download label; `None` is the default group.
    pub label: Option<String>,
    /// The transfer speed in bytes per second, or `-1` before it is measured.
    pub speed: i64,
    /// The estimated remaining time in milliseconds, or `-1` when unknown.
    pub remaining: i64,
    /// The pages stored.
    pub finished: i32,
    /// The pages stored or failed.
    pub downloaded: i32,
    /// The number of pages, or `-1` before it is known.
    pub total: i32,
    /// The pages that are not stored, kept with the row.
    pub legacy: i32,
}

/// The stored code of a state.
#[must_use]
pub const fn state_code(state: DownloadState) -> i32 {
    match state {
        DownloadState::Invalid => -1,
        DownloadState::None => 0,
        DownloadState::Waiting => 1,
        DownloadState::Downloading => 2,
        DownloadState::Finished => 3,
        DownloadState::Failed => 4,
    }
}

/// The state of a stored code; an unknown code is [`DownloadState::Invalid`].
#[must_use]
pub const fn state_from_code(code: i32) -> DownloadState {
    match code {
        0 => DownloadState::None,
        1 => DownloadState::Waiting,
        2 => DownloadState::Downloading,
        3 => DownloadState::Finished,
        4 => DownloadState::Failed,
        _ => DownloadState::Invalid,
    }
}

impl Item {
    /// A new download of `gallery` in its directory `dirname`, not started.
    #[must_use]
    pub fn new(
        gallery: &GalleryItemSummary,
        dirname: String,
        label: Option<String>,
        time: i64,
    ) -> Self {
        Self {
            gallery: stored_gallery(gallery),
            dirname: Some(dirname),
            artists: Vec::new(),
            state: DownloadState::None,
            time,
            label,
            speed: -1,
            remaining: -1,
            finished: 0,
            downloaded: 0,
            total: -1,
            legacy: 0,
        }
    }

    /// The download a stored row describes.
    #[must_use]
    pub fn from_row(row: DownloadInfo) -> Self {
        Self {
            gallery: row.gallery,
            dirname: row.dirname,
            artists: row.artists,
            state: state_from_code(row.download.state),
            time: row.download.time,
            label: row.download.label,
            speed: -1,
            remaining: -1,
            finished: 0,
            downloaded: 0,
            total: -1,
            legacy: row.download.legacy,
        }
    }

    /// The stored row of the download.
    #[must_use]
    pub fn to_row(&self) -> DownloadInfo {
        DownloadInfo {
            gallery: self.gallery.clone(),
            dirname: self.dirname.clone(),
            artists: self.artists.clone(),
            download: Download {
                gid: self.gallery.gid,
                state: state_code(self.state),
                legacy: self.legacy,
                time: self.time,
                label: self.label.clone(),
            },
        }
    }

    /// The gallery identifier.
    #[must_use]
    pub fn gid(&self) -> i64 {
        self.gallery.gid
    }

    /// The title shown for the download: the Japanese one when it is preferred
    /// and not empty, else the title, else the other one.
    #[must_use]
    pub fn title(&self, prefer_japanese: bool) -> &str {
        suitable_title(
            self.gallery.title.as_deref(),
            self.gallery.title_jpn.as_deref(),
            prefer_japanese,
        )
    }

    /// The gallery as the spider reads it.
    #[must_use]
    pub fn summary(&self) -> GalleryItemSummary {
        let gallery = &self.gallery;
        GalleryItemSummary {
            gallery_id: gallery.gid,
            title: gallery.title.clone().unwrap_or_default(),
            token: gallery.token.clone(),
            title_japanese: gallery.title_jpn.clone(),
            thumbnail_key: gallery.thumb_key.clone().unwrap_or_default(),
            category: gallery.category,
            posted: gallery.posted.clone().unwrap_or_default(),
            uploader: gallery.uploader.clone(),
            disowned: false,
            rating: gallery.rating,
            rated: false,
            tags: gallery.simple_tags.clone().unwrap_or_default(),
            page_count: gallery.pages,
            thumbnail_width: 0,
            thumbnail_height: 0,
            language: gallery.simple_language.clone(),
            favorite_slot: gallery.favorite_slot,
            favorite_name: None,
            favorite_note: None,
        }
    }

    /// Whether `other` takes this download's place in every order and every
    /// filter of the list: the two differ at most in the directory, the speed,
    /// the remaining time and the page counters.
    #[must_use]
    pub fn listed_like(&self, other: &Self) -> bool {
        self.state == other.state
            && self.time == other.time
            && self.label == other.label
            && self.artists == other.artists
            && self.gallery == other.gallery
    }

    /// The runtime counters and state.
    pub(crate) fn progress(&self) -> DownloadProgressSnapshot {
        DownloadProgressSnapshot {
            state: self.state,
            speed_bytes_per_second: self.speed,
            remaining_milliseconds: self.remaining,
            finished: self.finished,
            downloaded: self.downloaded,
            total: self.total,
            page_counter: self.legacy,
        }
    }

    /// Takes over the runtime counters and state of `snapshot`.
    pub(crate) fn apply(&mut self, snapshot: &DownloadProgressSnapshot) {
        self.state = snapshot.state;
        self.speed = snapshot.speed_bytes_per_second;
        self.remaining = snapshot.remaining_milliseconds;
        self.finished = snapshot.finished;
        self.downloaded = snapshot.downloaded;
        self.total = snapshot.total;
        self.legacy = snapshot.page_counter;
    }

    /// The facts the catalog orders and filters by.
    pub(crate) fn catalog_entry(&self) -> DownloadCatalogEntry {
        DownloadCatalogEntry {
            gallery_id: self.gallery.gid,
            title: self.gallery.title.clone(),
            title_jpn: self.gallery.title_jpn.clone(),
            time: self.time,
            pages: self.gallery.pages,
            label: self.label.clone(),
            state: state_code(self.state),
            artists: self.artists.clone(),
            simple_tags: self.gallery.simple_tags.clone().unwrap_or_default(),
        }
    }
}

/// The title shown for a gallery: the preferred one unless it is missing or
/// empty, else the other one, else an empty text.
pub(crate) fn suitable_title<'a>(
    title: Option<&'a str>,
    japanese: Option<&'a str>,
    prefer_japanese: bool,
) -> &'a str {
    let (preferred, other) = if prefer_japanese {
        (japanese, title)
    } else {
        (title, japanese)
    };
    preferred
        .filter(|title| !title.is_empty())
        .or(other)
        .unwrap_or("")
}

/// The stored form of a listed gallery.
#[must_use]
pub fn stored_gallery(gallery: &GalleryItemSummary) -> Gallery {
    Gallery {
        gid: gallery.gallery_id,
        token: gallery.token.clone(),
        title: Some(gallery.title.clone()),
        title_jpn: gallery.title_japanese.clone(),
        thumb_key: Some(gallery.thumbnail_key.clone()),
        category: gallery.category,
        posted: Some(gallery.posted.clone()),
        uploader: gallery.uploader.clone(),
        rating: gallery.rating,
        simple_tags: Some(gallery.tags.clone()),
        pages: gallery.page_count,
        simple_language: gallery.language.clone(),
        favorite_slot: gallery.favorite_slot,
    }
}

#[cfg(test)]
mod tests;
