//! What the gallery detail screen's torrent and archive lists need of the
//! host: the lists, the archive request, the title an archive is named by and
//! the metadata written for a requested archive.

use ehviewer_domain::contracts::{
    ArchiveListPage, ArchiveOption, GalleryItemSummary, GalleryTagGroup, TorrentEntry,
};

use super::{Failure, Work};

/// The torrents of a gallery with the key its tracker address needs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Torrents {
    /// The torrents in the site's order.
    pub torrents: Vec<TorrentEntry>,
    /// The tracker key of the signed-in user; `None` for a guest.
    pub key: Option<String>,
}

/// The torrent and archive lists' side of the host.
pub trait Transfers: Send + Sync {
    /// Reads the gallery's torrents and the tracker key.
    fn torrents(&self, gallery_id: i64, token: String) -> Work<Result<Torrents, Failure>>;

    /// Reads the gallery's archive options with the account's funds.
    fn archives(&self, gallery_id: i64, token: String) -> Work<Result<ArchiveListPage, Failure>>;

    /// Asks the site for the archive `option` of the gallery and returns the
    /// address to download it from; `None` when the site hands it to its own
    /// clients.
    fn request_archive(
        &self,
        gallery_id: i64,
        token: String,
        option: ArchiveOption,
    ) -> Work<Result<Option<String>, Failure>>;

    /// Whether the setting shows the Japanese titles.
    fn prefers_japanese_title(&self) -> bool;

    /// Whether the setting writes the metadata of a gallery whose archive was
    /// requested to its download directory.
    fn archive_metadata(&self) -> bool;

    /// Writes the metadata file of the gallery, with the tags of its detail
    /// page, to its download directory, which is made when it is missing.
    fn write_archive_metadata(
        &self,
        gallery: GalleryItemSummary,
        tag_groups: Vec<GalleryTagGroup>,
    ) -> Work<Result<(), Failure>>;
}
