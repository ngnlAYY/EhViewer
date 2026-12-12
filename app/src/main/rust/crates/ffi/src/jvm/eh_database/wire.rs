//! CBOR records of `eh.db` rows, field for field like the Room entities.
//!
//! Kotlin encodes the same names in the same order (`EhDatabaseWire.kt`); the
//! goldens in `tests` pin both sides. No `Debug`: rows carry stored values.

use anyhow::{Result, bail};
use ehviewer_storage::downloads::{Artist, Dirname, Download, DownloadInfo, GroupCount};
use ehviewer_storage::library::Gallery;
use ehviewer_storage::lists::{DownloadLabel, Filter, FilterMode, QuickSearch};
use ehviewer_storage::paging::Page;
use serde::{Deserialize, Serialize};

/// `GalleryEntity`.
#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct GalleryWire {
    pub(super) gid: i64,
    pub(super) token: String,
    pub(super) title: Option<String>,
    pub(super) title_jpn: Option<String>,
    pub(super) thumb_key: Option<String>,
    pub(super) category: i32,
    pub(super) posted: Option<String>,
    pub(super) uploader: Option<String>,
    pub(super) rating: f32,
    pub(super) simple_tags: Option<Vec<String>>,
    pub(super) pages: i32,
    pub(super) simple_language: Option<String>,
    pub(super) favorite_slot: i32,
}

impl From<Gallery> for GalleryWire {
    fn from(row: Gallery) -> Self {
        Self {
            gid: row.gid,
            token: row.token,
            title: row.title,
            title_jpn: row.title_jpn,
            thumb_key: row.thumb_key,
            category: row.category,
            posted: row.posted,
            uploader: row.uploader,
            rating: row.rating,
            simple_tags: row.simple_tags,
            pages: row.pages,
            simple_language: row.simple_language,
            favorite_slot: row.favorite_slot,
        }
    }
}

impl From<GalleryWire> for Gallery {
    fn from(row: GalleryWire) -> Self {
        Self {
            gid: row.gid,
            token: row.token,
            title: row.title,
            title_jpn: row.title_jpn,
            thumb_key: row.thumb_key,
            category: row.category,
            posted: row.posted,
            uploader: row.uploader,
            rating: row.rating,
            simple_tags: row.simple_tags,
            pages: row.pages,
            simple_language: row.simple_language,
            favorite_slot: row.favorite_slot,
        }
    }
}

/// `DownloadEntity` without its `@Ignore` progress fields.
#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct DownloadWire {
    pub(super) gid: i64,
    pub(super) state: i32,
    pub(super) legacy: i32,
    pub(super) time: i64,
    pub(super) label: Option<String>,
}

impl From<Download> for DownloadWire {
    fn from(row: Download) -> Self {
        Self {
            gid: row.gid,
            state: row.state,
            legacy: row.legacy,
            time: row.time,
            label: row.label,
        }
    }
}

impl From<DownloadWire> for Download {
    fn from(row: DownloadWire) -> Self {
        Self {
            gid: row.gid,
            state: row.state,
            legacy: row.legacy,
            time: row.time,
            label: row.label,
        }
    }
}

/// `DownloadInfo`: the gallery, the joined dirname, the artists and the row.
#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct DownloadInfoWire {
    pub(super) gallery: GalleryWire,
    pub(super) dirname: Option<String>,
    pub(super) artists: Vec<String>,
    pub(super) download: DownloadWire,
}

impl From<DownloadInfo> for DownloadInfoWire {
    fn from(row: DownloadInfo) -> Self {
        Self {
            gallery: row.gallery.into(),
            dirname: row.dirname,
            artists: row.artists,
            download: row.download.into(),
        }
    }
}

impl From<DownloadInfoWire> for DownloadInfo {
    fn from(row: DownloadInfoWire) -> Self {
        Self {
            gallery: row.gallery.into(),
            dirname: row.dirname,
            artists: row.artists,
            download: row.download.into(),
        }
    }
}

/// `DownloadArtist`: each artist keeps its own `GID`.
#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ArtistWire {
    pub(super) gid: i64,
    pub(super) artist: String,
}

impl From<ArtistWire> for Artist {
    fn from(row: ArtistWire) -> Self {
        Self {
            gid: row.gid,
            artist: row.artist,
        }
    }
}

/// `DownloadDirname`.
#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct DirnameWire {
    pub(super) gid: i64,
    pub(super) dirname: String,
}

impl From<DirnameWire> for Dirname {
    fn from(row: DirnameWire) -> Self {
        Self {
            gid: row.gid,
            dirname: row.dirname,
        }
    }
}

/// One entry of `countByLabel`/`countByArtist`, in query order.
#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct GroupCountWire {
    pub(super) key: Option<String>,
    pub(super) count: i32,
}

impl From<GroupCount> for GroupCountWire {
    fn from(row: GroupCount) -> Self {
        Self {
            key: row.key,
            count: row.count,
        }
    }
}

/// `DownloadLabel`.
#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct LabelWire {
    pub(super) label: String,
    pub(super) position: i32,
    pub(super) id: Option<i64>,
}

impl From<DownloadLabel> for LabelWire {
    fn from(row: DownloadLabel) -> Self {
        Self {
            label: row.label,
            position: row.position,
            id: row.id,
        }
    }
}

impl From<LabelWire> for DownloadLabel {
    fn from(row: LabelWire) -> Self {
        Self {
            label: row.label,
            position: row.position,
            id: row.id,
        }
    }
}

/// `QuickSearch`.
#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct QuickSearchWire {
    pub(super) id: Option<i64>,
    pub(super) name: String,
    pub(super) mode: i32,
    pub(super) category: i32,
    pub(super) keyword: Option<String>,
    pub(super) advance_search: i32,
    pub(super) min_rating: i32,
    pub(super) page_from: i32,
    pub(super) page_to: i32,
    pub(super) position: i32,
}

impl From<QuickSearch> for QuickSearchWire {
    fn from(row: QuickSearch) -> Self {
        Self {
            id: row.id,
            name: row.name,
            mode: row.mode,
            category: row.category,
            keyword: row.keyword,
            advance_search: row.advance_search,
            min_rating: row.min_rating,
            page_from: row.page_from,
            page_to: row.page_to,
            position: row.position,
        }
    }
}

impl From<QuickSearchWire> for QuickSearch {
    fn from(row: QuickSearchWire) -> Self {
        Self {
            id: row.id,
            name: row.name,
            mode: row.mode,
            category: row.category,
            keyword: row.keyword,
            advance_search: row.advance_search,
            min_rating: row.min_rating,
            page_from: row.page_from,
            page_to: row.page_to,
            position: row.position,
        }
    }
}

/// `Filter`; `mode` is `FilterMode.field`, its ordinal.
#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct FilterWire {
    pub(super) mode: i32,
    pub(super) text: String,
    pub(super) enable: bool,
    pub(super) id: Option<i64>,
}

impl From<Filter> for FilterWire {
    fn from(row: Filter) -> Self {
        let mode = match row.mode {
            FilterMode::Title => 0,
            FilterMode::Uploader => 1,
            FilterMode::Tag => 2,
            FilterMode::TagNamespace => 3,
            FilterMode::Commenter => 4,
            FilterMode::Comment => 5,
        };
        Self {
            mode,
            text: row.text,
            enable: row.enable,
            id: row.id,
        }
    }
}

impl TryFrom<FilterWire> for Filter {
    type Error = anyhow::Error;

    fn try_from(row: FilterWire) -> Result<Self> {
        let mode = match row.mode {
            0 => FilterMode::Title,
            1 => FilterMode::Uploader,
            2 => FilterMode::Tag,
            3 => FilterMode::TagNamespace,
            4 => FilterMode::Commenter,
            5 => FilterMode::Comment,
            _ => bail!("Unknown filter mode"),
        };
        Ok(Self {
            mode,
            text: row.text,
            enable: row.enable,
            id: row.id,
        })
    }
}

/// `PagingSource.LoadResult.Page<Int, GalleryEntity>`.
#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PageWire {
    pub(super) data: Vec<GalleryWire>,
    pub(super) prev_key: Option<i32>,
    pub(super) next_key: Option<i32>,
    pub(super) items_before: i32,
    pub(super) items_after: i32,
}

impl From<Page<Gallery>> for PageWire {
    fn from(page: Page<Gallery>) -> Self {
        Self {
            data: page.data.into_iter().map(GalleryWire::from).collect(),
            prev_key: page.prev_key,
            next_key: page.next_key,
            items_before: page.items_before,
            items_after: page.items_after,
        }
    }
}

#[cfg(test)]
mod tests;
