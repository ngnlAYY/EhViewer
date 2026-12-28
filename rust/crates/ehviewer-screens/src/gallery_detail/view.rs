//! What the gallery detail screen shows.

use std::sync::Arc;

use ehviewer_domain::contracts::{
    ArchiveFunds, GalleryComment, GalleryDetailPage, GalleryItemSummary, GalleryTagGroup,
    GalleryTagVote, GalleryVersionSummary, TorrentEntry,
};
use ehviewer_domain::download::DownloadState;
use ehviewer_domain::gallery_versions::Reuse;
use ehviewer_thumbnail::request::Request;

use super::previews::LoadState;
use super::{GalleryDetailModel, Shown};
use crate::env::Failure;
use crate::gallery_actions;
use crate::gallery_update;
use crate::navigator::{Command, Query, Target, query};

/// A dialog the screen shows; the answers are the model's inputs.
#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    /// The tags to add to the gallery are asked for.
    AddTags,
    /// Clearing the image cache is confirmed.
    ConfirmClearCache,
    /// The gallery has to be downloaded before it is exported.
    DownloadFirst,
    /// Reading from the page the link opened the gallery at is offered.
    ReadFrom {
        /// The page the link names.
        page: i32,
    },
    /// Filtering out the uploader's galleries is confirmed.
    FilterUploader {
        /// The uploader.
        uploader: String,
    },
    /// Filtering out the galleries with the tag is confirmed.
    FilterTag {
        /// The tag as `namespace:text`.
        tag: String,
    },
    /// The rating is asked for.
    Rating {
        /// The stars the picker starts at.
        initial: f32,
    },
    /// The information sheet of the loaded page.
    Info,
    /// The gallery's torrents; picking one opens its magnet link.
    Torrents {
        /// The torrents in the site's order.
        torrents: Vec<TorrentEntry>,
    },
    /// The gallery's archive options with the account's funds; picking one
    /// requests it.
    Archives {
        /// The account's funds; `None` when the site gave none.
        funds: Option<ArchiveFunds>,
        /// The options that download from the site, in the site's order.
        regular: Vec<ArchiveRow>,
        /// The options that download through H@H, in the site's order.
        hath: Vec<ArchiveRow>,
    },
}

/// How an archive option is named.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ArchiveLabel {
    /// The original resolution.
    Original,
    /// A resample.
    Resample,
    /// The name the site gave the option.
    Server(String),
}

/// How an archive option's cost reads.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CostLabel {
    /// The option is free.
    Free,
    /// The cost as the site wrote it.
    Text(String),
}

/// One archive option of the dialog.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArchiveRow {
    /// The option's index among the site's options; the pick names it.
    pub source: usize,
    /// How the option is named.
    pub name: ArchiveLabel,
    /// How its cost reads.
    pub cost: CostLabel,
    /// The estimated size as the site wrote it.
    pub size: String,
}

/// A message the screen shows and forgets.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// The action needs a signed-in account.
    SignInFirst,
    /// The tags were voted.
    TagsVoted,
    /// The tag vote failed.
    VoteFailed(Failure),
    /// The image cache was cleared.
    CacheCleared,
    /// The archive was exported.
    Exported,
    /// The archive could not be exported.
    ExportFailed,
    /// The uploader filter was added.
    FilterAdded,
    /// The rating was sent.
    Rated,
    /// The rating could not be sent.
    RateFailed,
    /// The gallery has no torrents.
    NoTorrents,
    /// The gallery has no archives.
    NoArchives,
    /// The archive download started.
    ArchiveStarted,
    /// The download manager refused the archive's address.
    ArchiveDownloadFailed,
    /// The torrents, the archive options or the archive could not be read.
    TransferFailed(Failure),
    /// No browser can open the link.
    NoBrowser,
}

/// The gallery's favorite status.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Favorite {
    /// The favorite slot: `-2` none, `-1` local, `0..=9` a cloud category.
    pub slot: i32,
    /// The name of the cloud category.
    pub name: Option<String>,
    /// The note of the cloud favorite.
    pub note: Option<String>,
}

/// The gallery's rating.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rating {
    /// The stars.
    pub value: f32,
    /// How many ratings were given.
    pub count: i32,
}

/// What the preview below the body says of the comments that are not
/// previewed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommentsFooter {
    /// The gallery has no comments.
    NoComments,
    /// Every comment is previewed.
    NoMoreComments,
    /// More comments wait on the comments screen.
    MoreComments,
}

/// The first comments of the gallery.
#[derive(Clone, Debug, PartialEq)]
pub struct CommentsPreview {
    /// The previewed comments.
    pub comments: Vec<GalleryComment>,
    /// What the footer says.
    pub footer: CommentsFooter,
}

/// What a loaded page adds to the header.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    /// The favorite status.
    pub favorite: Favorite,
    /// The rating.
    pub rating: Rating,
    /// The newer versions of the gallery. The last may be one the page does
    /// not list, without title and time.
    pub newer_versions: Vec<GalleryVersionSummary>,
    /// The update the screen offers.
    pub update: Option<UpdateCard>,
    /// How many torrents the gallery has.
    pub torrents: i32,
    /// Whether previews are loading.
    pub previews_state: LoadState,
}

/// Which update the screen offers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateKind {
    /// From the gallery's download to its newest version; the card stands in
    /// place of the line of newer versions.
    Downloaded,
    /// To the shown gallery, which is not downloaded, from the download of an
    /// earlier version.
    Earlier,
}

/// The card that offers an update.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UpdateCard {
    /// Which update it offers.
    pub kind: UpdateKind,
    /// The verdict, once judged; `None` also when it could not be.
    pub reuse: Option<Reuse>,
    /// Whether the judgement runs.
    pub checking: bool,
}

/// What is known below the header.
#[derive(Clone, Debug, PartialEq)]
pub enum Detail {
    /// The page is loading.
    Loading,
    /// The load failed with this failure; a tap retries.
    Failed(Failure),
    /// The page.
    Loaded(Box<Loaded>),
}

/// A gallery the screen shows, from the page or from the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    /// The gallery.
    pub gallery: GalleryItemSummary,
    /// The cover.
    pub cover: Request,
    /// The page the read button opens, from zero.
    pub read_page: i32,
    /// The gallery's download, when it has one.
    pub download: Option<DownloadState>,
    /// What the page adds.
    pub detail: Detail,
}

/// The screen's body.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// Nothing is known yet.
    Loading,
    /// The load failed before anything showed; a tap retries.
    Failed(Failure),
    /// A gallery shows.
    Content(Box<Content>),
}

/// What the screen shows.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// The body.
    pub body: Body,
    /// The dialog.
    pub dialog: Option<Dialog>,
    /// The message being shown.
    pub notice: Option<Notice>,
    /// Whether a step runs that the screen waits for: reading the torrents or
    /// the archive options, or exporting the archive.
    pub busy: bool,
    /// The label question and the message of the gallery's download.
    pub actions: gallery_actions::View,
    /// The update dialog.
    pub update: Option<gallery_update::View>,
}

/// The gallery list of `mode`, narrowed to `category` and `keyword`.
pub(crate) fn list(mode: i32, category: i32, keyword: Option<String>) -> Target {
    Target::GalleryList(Query {
        category,
        keyword,
        ..query::blank(mode)
    })
}

/// The navigation that opens the reader on `gallery` at `page` (from zero).
pub(crate) fn open_reader(gallery: &GalleryItemSummary, page: i32) -> Command {
    Command::Navigate {
        destination: Target::Reader {
            gid: gallery.gallery_id,
            token: gallery.token.clone(),
            page,
        },
        single_top: false,
    }
}

impl GalleryDetailModel {
    /// Whether the loaded gallery's page count differs from what its
    /// finished, failed or idle download stored.
    #[must_use]
    pub fn download_outdated(&self) -> bool {
        let Shown::Detail(page) = &self.shown else {
            return false;
        };
        let Some(download) = self.details.download(self.gallery_id) else {
            return false;
        };
        if matches!(
            download.state,
            DownloadState::Invalid | DownloadState::Waiting | DownloadState::Downloading
        ) {
            return false;
        }
        let page_count = page.detail.gallery_info.page_count;
        page_count > 0 && page_count != download.pages
    }

    /// The tags of the loaded page by namespace; empty before it loads.
    #[must_use]
    pub fn tag_groups(&self) -> &[GalleryTagGroup] {
        match &self.shown {
            Shown::Detail(page) => &page.tag_groups,
            _ => &[],
        }
    }

    /// The vote the account cast on the tag `text` of `namespace`, while the
    /// loaded page shows.
    #[must_use]
    pub fn vote_of(&self, namespace: &str, text: &str) -> Option<GalleryTagVote> {
        if self.shown_error().is_some() {
            return None;
        }
        self.tag_groups()
            .iter()
            .filter(|group| group.namespace == namespace)
            .flat_map(|group| &group.tags)
            .find(|tag| tag.text == text)
            .map(|tag| tag.vote)
    }

    /// The columns of the preview grid, as the thumbnail columns setting
    /// says; at least one.
    #[must_use]
    pub fn preview_columns(&self) -> u32 {
        u32::try_from(self.lists.display().thumb_columns)
            .unwrap_or(1)
            .max(1)
    }

    /// Whether the tags show the account's votes and underline the solid
    /// ones, as the vote status setting says.
    #[must_use]
    pub fn shows_vote_status(&self) -> bool {
        self.lists.display().vote_status
    }

    pub(super) fn body(&self) -> Body {
        let Some(gallery) = self.summary() else {
            return match self.shown_error() {
                Some(failure) => Body::Failed(failure.clone()),
                None => Body::Loading,
            };
        };
        let detail = match (&self.shown, self.shown_error()) {
            (_, Some(failure)) => Detail::Failed(failure.clone()),
            (Shown::Detail(page), None) => Detail::Loaded(Box::new(self.loaded(page))),
            _ => Detail::Loading,
        };
        Body::Content(Box::new(Content {
            cover: Request::gallery(&gallery.thumbnail_key, self.lists.ex_hentai(), None),
            read_page: self.read_page,
            download: self
                .details
                .download(self.gallery_id)
                .map(|download| download.state),
            gallery: gallery.clone(),
            detail,
        }))
    }

    fn loaded(&self, page: &GalleryDetailPage) -> Loaded {
        let info = &page.detail.gallery_info;
        Loaded {
            favorite: Favorite {
                slot: info.favorite_slot,
                name: info.favorite_name.clone(),
                note: info.favorite_note.clone(),
            },
            rating: Rating {
                value: info.rating,
                count: page.detail.rating_count,
            },
            newer_versions: self.newer.clone(),
            update: self.update_card(),
            torrents: page.detail.torrent_count,
            previews_state: self.previews.state().clone(),
        }
    }

    /// The gallery shows as the page when it loaded, else as the list gave it.
    pub(super) fn summary(&self) -> Option<&GalleryItemSummary> {
        match &self.shown {
            Shown::Nothing => None,
            Shown::Listed(gallery) => Some(gallery),
            Shown::Detail(page) => Some(&page.detail.gallery_info),
        }
    }

    pub(super) fn summary_mut(&mut self) -> Option<&mut GalleryItemSummary> {
        match &mut self.shown {
            Shown::Nothing => None,
            Shown::Listed(gallery) => Some(gallery),
            Shown::Detail(page) => Some(&mut Arc::make_mut(page).detail.gallery_info),
        }
    }
}
