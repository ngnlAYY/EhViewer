//! What the gallery detail screen shows.

use ehviewer_domain::contracts::{
    ArchiveFunds, GalleryComment, GalleryDetailPage, GalleryItemSummary, GalleryTagGroup,
    GalleryVersionSummary, TorrentEntry,
};
use ehviewer_domain::display_rules::rating_bucket;
use ehviewer_domain::download::DownloadState;
use ehviewer_thumbnail::request::Request;

use super::previews::{Item, LoadState};
use super::{GalleryDetailModel, Shown};
use crate::env::Failure;
use crate::gallery_actions;
use crate::navigator::{Command, Target};

/// A dialog the screen shows; the answers are the model's inputs.
#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    /// The tags to add to the gallery are asked for.
    AddTags,
    /// Clearing the image cache is confirmed.
    ConfirmClearCache,
    /// The gallery has to be downloaded before it is exported.
    DownloadFirst,
    /// The link opened the gallery at `page`; reading from it is offered.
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
    /// The rating is asked for, starting at `initial` stars.
    Rating {
        /// The stars the picker starts at.
        initial: f32,
    },
    /// The information sheet of the loaded page.
    Info,
    /// Removing the gallery's download is confirmed, with a box to delete its
    /// files too.
    ConfirmRemoveDownload {
        /// The gallery's title.
        title: String,
        /// Whether the box starts checked.
        remove_files: bool,
    },
    /// Where to put the gallery among the favorites is asked, with the note of
    /// a cloud favorite: the rows are the removal when `remove_row`, the local
    /// favorites and then `names`.
    FavoriteSlot {
        /// The names of the ten cloud categories.
        names: Vec<String>,
        /// Whether the first row removes the favorite.
        remove_row: bool,
        /// The note the field starts with.
        note: String,
    },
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

/// Which of the torrent and archive requests are running.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Transferring {
    /// The torrents are being read.
    pub torrents: bool,
    /// The archive options are being read.
    pub archives: bool,
    /// An archive is being requested.
    pub request: bool,
}

/// A message the screen shows and forgets.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// The site's event pane.
    Event(String),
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
    /// The download could not be removed.
    RemoveFailed(Failure),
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
    /// The gallery was added to the favorites.
    Favorited,
    /// The gallery could not be added to the favorites.
    FavoriteFailed,
    /// The gallery was removed from the favorites.
    Unfavorited,
    /// The gallery could not be removed from the favorites.
    UnfavoriteFailed,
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
    /// The rating's text, `1..=10`; `None` has no text.
    pub bucket: Option<u8>,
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
    /// The tags by namespace.
    pub tags: Vec<GalleryTagGroup>,
    /// The newer versions of the gallery.
    pub newer_versions: Vec<GalleryVersionSummary>,
    /// How many torrents the gallery has.
    pub torrents: i32,
    /// Which torrent and archive requests are running.
    pub transferring: Transferring,
    /// The comments preview; `None` when the setting hides the comments.
    pub comments: Option<CommentsPreview>,
    /// The preview grid: every position with its image once loaded.
    pub previews: Vec<Item>,
    /// Whether previews are loading.
    pub previews_state: LoadState,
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
    /// The label question and the message of the gallery's download.
    pub actions: gallery_actions::View,
}

/// The destination of a link to a gallery's list of galleries.
pub(crate) fn list(mode: i32, category: i32, keyword: Option<String>) -> Target {
    Target::GalleryList(crate::navigator::Query {
        mode,
        previous: None,
        next: None,
        seek: None,
        range: 0,
        category,
        keyword,
        image_hash: None,
        language: -1,
        advanced_search: -1,
        minimum_rating: -1,
        page_from: -1,
        page_to: -1,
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
            read_page: self.details.read_page(self.gallery_id),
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
                bucket: rating_bucket(info.rating).ok().flatten(),
                value: info.rating,
                count: page.detail.rating_count,
            },
            tags: page.tag_groups.clone(),
            newer_versions: page.detail.newer_versions.clone(),
            torrents: page.detail.torrent_count,
            transferring: self.transfer.busy,
            comments: self.comments_preview(),
            previews: self.previews.items(),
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
            Shown::Detail(page) => Some(&mut page.detail.gallery_info),
        }
    }
}
