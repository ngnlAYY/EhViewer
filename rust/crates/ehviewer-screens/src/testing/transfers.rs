//! The torrent and archive lists' side of the host over memory.

use std::sync::Mutex;

use ehviewer_domain::contracts::{
    ArchiveFunds, ArchiveListPage, ArchiveOption, GalleryItemSummary, GalleryTagGroup, TorrentEntry,
};
use ehviewer_locks::Locked;

use super::Queue;
use super::details::answer;
use crate::env::{Failure, Torrents, Transfers, Work};

/// A torrent named `name` with the info hash `hash`.
pub(crate) fn torrent(name: &str, hash: &str) -> TorrentEntry {
    TorrentEntry {
        outdated: false,
        posted: "2024-01-02".to_owned(),
        size: "1.5 MiB".to_owned(),
        seeds: 3,
        peers: 2,
        downloads: 9,
        uploader: "someone".to_owned(),
        info_hash: hash.to_owned(),
        name: name.to_owned(),
    }
}

/// An archive option of resolution `resolution` costing `cost`.
pub(crate) fn archive(resolution: &str, name: &str, cost: &str, is_hath: bool) -> ArchiveOption {
    ArchiveOption {
        resolution: resolution.to_owned(),
        name: name.to_owned(),
        size: "10 MiB".to_owned(),
        cost: cost.to_owned(),
        is_hath,
    }
}

/// Archive options with funds.
pub(crate) fn archives(options: Vec<ArchiveOption>) -> ArchiveListPage {
    ArchiveListPage {
        options,
        funds: Some(ArchiveFunds { gp: 12, credit: 3 }),
    }
}

/// The lists of the host: the answers a test releases one by one and the
/// requests it records.
#[derive(Default)]
pub(crate) struct ScriptedTransfers {
    pub torrents: Queue<Result<Torrents, Failure>>,
    pub archives: Queue<Result<ArchiveListPage, Failure>>,
    pub requests: Queue<Result<Option<String>, Failure>>,
    pub requested: Mutex<Vec<String>>,
    pub japanese: Mutex<bool>,
    pub metadata: Mutex<bool>,
    pub written: Mutex<Vec<(i64, Vec<GalleryTagGroup>)>>,
    pub writes: Queue<Result<(), Failure>>,
    pub reads: Mutex<usize>,
}

impl Transfers for ScriptedTransfers {
    fn torrents(&self, _gallery_id: i64, _token: String) -> Work<Result<Torrents, Failure>> {
        *self.reads.locked() += 1;
        answer(&self.torrents)
    }

    fn archives(&self, _gallery_id: i64, _token: String) -> Work<Result<ArchiveListPage, Failure>> {
        *self.reads.locked() += 1;
        answer(&self.archives)
    }

    fn request_archive(
        &self,
        _gallery_id: i64,
        _token: String,
        option: ArchiveOption,
    ) -> Work<Result<Option<String>, Failure>> {
        self.requested.locked().push(option.resolution);
        answer(&self.requests)
    }

    fn prefers_japanese_title(&self) -> bool {
        *self.japanese.locked()
    }

    fn archive_metadata(&self) -> bool {
        *self.metadata.locked()
    }

    fn write_archive_metadata(
        &self,
        gallery: GalleryItemSummary,
        tag_groups: Vec<GalleryTagGroup>,
    ) -> Work<Result<(), Failure>> {
        self.written.locked().push((gallery.gallery_id, tag_groups));
        answer(&self.writes)
    }
}
