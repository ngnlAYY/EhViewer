//! The records of the gallery detail screen's surface.

use super::super::appearance::CategoryColor;
use super::super::comments::CommentCard;
use super::super::gallery_list::ActionsSnapshot;
use super::super::images::{PreviewKey, ThumbnailKey};
use super::super::rows::RowPatch;
use super::super::update::UpdateDialogSnapshot;

/// The labels of the toolbar's actions.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DetailLabels {
    /// The share action.
    pub share: String,
    /// The add tag entry.
    pub add_tag: String,
    /// The refresh entry.
    pub refresh: String,
    /// The clear image cache entry.
    pub clear_cache: String,
    /// The open with another application entry.
    pub open_in_browser: String,
    /// The export as archive entry.
    pub export_archive: String,
}

/// The card of the header that lists the gallery's facts.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct InfoCard {
    /// The language label.
    pub language: String,
    /// The size as the site wrote it.
    pub size: String,
    /// How many times the gallery was favorited, as text.
    pub favored: String,
    /// The page count, as text.
    pub pages: String,
    /// When the gallery was posted.
    pub posted: String,
}

/// One tag chip.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DetailTag {
    /// The tag as `namespace:text`, which the inputs take.
    pub value: String,
    /// The text on the chip, translated where translations are shown.
    pub text: String,
    /// Whether the site marks the tag as weak.
    pub weak: bool,
    /// Whether the chip is underlined as a solid tag; only while the vote
    /// status shows.
    pub solid: bool,
    /// The account's vote, `+1` or `-1`, while the vote status shows.
    pub vote: Option<String>,
}

/// A namespace and its tags.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DetailTagGroup {
    /// The namespace's text, translated where translations are shown.
    pub namespace: String,
    /// The tags.
    pub tags: Vec<DetailTag>,
}

/// An entry of a tag's long-press menu.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum TagAction {
    /// Search the tag.
    Search,
    /// Copy the tag.
    Copy,
    /// Copy the translation.
    CopyTranslation,
    /// Open the wiki's definition.
    Definition,
    /// Add a blocker for the tag.
    Filter,
    /// Vote the tag up.
    VoteUp,
    /// Vote the tag down.
    VoteDown,
    /// Withdraw the vote.
    Withdraw,
}

/// A row of a tag's long-press menu.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct TagMenuRow {
    /// The action.
    pub action: TagAction,
    /// The row's text.
    pub label: String,
}

/// The first comments below the tags.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct CommentsPreview {
    /// The previewed comments, without their score and edit time.
    pub comments: Vec<CommentCard>,
    /// What the card's footer says.
    pub footer: String,
}

/// How the preview grid's load stands.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum PreviewState {
    /// Nothing loads and nothing failed.
    Idle,
    /// Preview pages load.
    Loading,
    /// The last load failed.
    Failed {
        /// The reason.
        message: String,
    },
}

/// One position of the preview grid.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct PreviewCell {
    /// The position in the gallery, from zero.
    pub position: i32,
    /// The image, once its page loaded.
    pub image: Option<PreviewKey>,
}

/// One of the newer versions to pick from.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct VersionRow {
    /// The version's title, or what names a version the page does not list.
    pub title: String,
    /// When the version was posted; empty when unknown.
    pub posted: String,
}

/// What the loaded page shows below the header.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DetailPage {
    /// The newer versions; empty for none.
    pub newer_versions: Vec<VersionRow>,
    /// The text of the newer versions banner.
    pub newer_text: String,
    /// Whether the gallery is a favorite.
    pub favorited: bool,
    /// The favorite button's text.
    pub favorite_text: String,
    /// The similar galleries button's text.
    pub similar_text: String,
    /// The archive button's text.
    pub archive_text: String,
    /// The torrent button's text.
    pub torrent_text: String,
    /// The rating in stars.
    pub rating: f32,
    /// The rating's text.
    pub rating_text: String,
    /// The tags by namespace.
    pub tags: Vec<DetailTagGroup>,
    /// The text of an empty tag list.
    pub no_tags_text: String,
    /// The comments preview; `None` when the setting hides it.
    pub comments: Option<CommentsPreview>,
    /// The positions of the preview grid `patch` places.
    pub previews: Vec<PreviewCell>,
    /// Where the positions go in the grid the caller holds.
    pub patch: RowPatch,
    /// How the grid's load stands.
    pub previews_state: PreviewState,
    /// The card that offers an update.
    #[uniffi(default = None)]
    pub update: Option<DetailUpdateCard>,
}

/// The card that offers to update a downloaded gallery. A tap on its button
/// opens the update dialog; a tap elsewhere opens the newer versions, as the
/// line of newer versions does.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DetailUpdateCard {
    /// Whether the card stands in place of the line of newer versions. When it
    /// does not, the shown gallery is the update and the line, if any, stays.
    pub replaces_line: bool,
    /// The card's title.
    pub title: String,
    /// The verdict or that it checks; `None` when there is nothing to say.
    pub verdict: Option<String>,
    /// Whether the check runs.
    pub checking: bool,
    /// The button's text.
    pub button: String,
}

/// What is known below the header.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
#[allow(
    clippy::large_enum_variant,
    reason = "a snapshot is built once per change and the loaded page is the common case"
)]
pub enum DetailState {
    /// The page loads.
    Loading,
    /// The load failed; a tap retries.
    Failed {
        /// The reason.
        message: String,
    },
    /// The page.
    Loaded {
        /// What it shows.
        page: DetailPage,
    },
}

/// The gallery the screen shows.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DetailContent {
    /// The cover.
    pub cover: ThumbnailKey,
    /// The category's badge.
    pub category: CategoryColor,
    /// The uploader; empty for none.
    pub uploader: String,
    /// The read button's text.
    pub read_text: String,
    /// The download button's text.
    pub download_text: String,
    /// The information card, once the page loaded.
    pub info: Option<InfoCard>,
    /// The columns of the preview grid.
    pub preview_columns: u32,
    /// What is known below the header.
    pub state: DetailState,
}

/// The screen's body.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
#[allow(
    clippy::large_enum_variant,
    reason = "a snapshot is built once per change and the content is the common case"
)]
pub enum DetailBody {
    /// Nothing is known yet.
    Loading,
    /// The load failed before anything showed; a tap retries.
    Failed {
        /// The reason.
        message: String,
    },
    /// A gallery shows.
    Content {
        /// The gallery.
        content: DetailContent,
    },
}

/// What a row of the information sheet does when tapped.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum InfoAction {
    /// Copies the value.
    Copy,
    /// Copies the value, which is the gallery's link.
    CopyLink,
    /// Opens the value, which is a link.
    Open,
}

/// A row of the information sheet.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct InfoRow {
    /// The key.
    pub key: String,
    /// The value; empty for none.
    pub value: String,
    /// What a tap does.
    pub action: InfoAction,
}

/// A torrent of the torrent dialog.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct TorrentRow {
    /// The torrent's name.
    pub name: String,
    /// When it was posted.
    pub posted: String,
    /// Who uploaded it.
    pub uploader: String,
    /// Its size.
    pub size: String,
    /// The seeds, peers and completed downloads.
    pub stats: String,
    /// Whether the site marks it as outdated.
    pub outdated: bool,
}

/// One balance of the archive dialog.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct FundsItem {
    /// The kind of funds, `GP` or `C`.
    pub kind: String,
    /// The amount with its digits grouped.
    pub amount: String,
}

/// An archive option of the archive dialog.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ArchiveItem {
    /// The option's index, which the pick names.
    pub source: u32,
    /// The option's name.
    pub name: String,
    /// The cost.
    pub cost: String,
    /// The estimated size.
    pub size: String,
}

/// A dialog the screen asks.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum DetailDialog {
    /// The tags to add; answered with `tags_chosen`.
    AddTags {
        /// The title.
        title: String,
        /// The field's label.
        hint: String,
    },
    /// Clearing the image cache; answered with `confirm`.
    ConfirmClearCache {
        /// The title.
        title: String,
        /// The question.
        message: String,
        /// The confirm button's text.
        confirm_text: String,
    },
    /// The gallery has to be downloaded first.
    DownloadFirst {
        /// The message.
        message: String,
    },
    /// Blocking the uploader or a tag; answered with `confirm`.
    ConfirmBlock {
        /// The question.
        message: String,
    },
    /// The rating; answered with `rating_chosen`.
    Rating {
        /// The title.
        title: String,
        /// The stars the picker starts at.
        initial: f32,
        /// The text of each rating from no star to five, in half stars.
        texts: Vec<String>,
    },
    /// The information sheet.
    Info {
        /// The title.
        title: String,
        /// The rows.
        rows: Vec<InfoRow>,
    },
    /// The torrents; answered with `pick_torrent`.
    Torrents {
        /// The title.
        title: String,
        /// The torrents.
        rows: Vec<TorrentRow>,
    },
    /// The archive options; answered with `pick_archive`.
    Archives {
        /// The funds' title.
        funds_title: String,
        /// The funds, when the site gave them.
        funds: Vec<FundsItem>,
        /// The options that download from the site.
        regular: Vec<ArchiveItem>,
        /// The options that download through H@H.
        hath: Vec<ArchiveItem>,
    },
}

/// The offer to read from the page a link named, shown as a message with an
/// action.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ReadOffer {
    /// The message.
    pub message: String,
    /// The action's text.
    pub action: String,
}

/// What the gallery detail screen shows.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DetailSnapshot {
    /// The bar's title; empty while nothing is known.
    pub title: String,
    /// The overflow menu's labels.
    pub labels: DetailLabels,
    /// The body.
    pub body: DetailBody,
    /// The dialog.
    pub dialog: Option<DetailDialog>,
    /// The text of the progress dialog while a step runs that the screen
    /// waits for.
    pub busy: Option<String>,
    /// The offer to read from a linked page.
    pub read_offer: Option<ReadOffer>,
    /// The message being shown.
    pub notice: Option<String>,
    /// The question of the download or favorite button and its message,
    /// answered through `EntryActions`.
    pub actions: ActionsSnapshot,
    /// The web page of the gallery, which the assistant sees.
    pub web_url: String,
    /// The update dialog, answered through `EntryUpdate`.
    #[uniffi(default = None)]
    pub update: Option<UpdateDialogSnapshot>,
}
