//! Data shared between the network parsers and the screens.
//!
//! Each type is a plain value produced by a response parser or consumed by a
//! screen. Optional fields are `None` when the remote page does not carry them.

use crate::gallery_versions::CurrentVersion;

/// Identity confirmed by a successful authentication response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInIdentity {
    /// The forum username.
    pub username: String,
}

/// The signed-in account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountProfile {
    /// The display name.
    pub display_name: String,
    /// The absolute avatar URL, or `None` when the account has no avatar.
    pub avatar: Option<String>,
}

/// The catalog fields needed to render, favorite, and open one gallery result.
#[derive(Debug, Clone, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct GalleryItemSummary {
    /// Gallery identifier.
    pub gallery_id: i64,
    /// Display title.
    pub title: String,
    /// The gallery access token required to open the detail page.
    pub token: String,
    /// Japanese title.
    pub title_japanese: Option<String>,
    /// The normalized thumbnail cache key.
    pub thumbnail_key: String,
    /// Category bit.
    pub category: i32,
    /// The source-provided posting time text.
    pub posted: String,
    /// The uploader display name, or `None` for absent/disowned uploaders.
    pub uploader: Option<String>,
    /// Whether the gallery is marked as disowned.
    pub disowned: bool,
    /// The parsed zero-to-five rating, or a negative value when unavailable.
    pub rating: f32,
    /// Whether the current account has rated the gallery.
    pub rated: bool,
    /// Simplified tag labels in source order.
    pub tags: Vec<String>,
    /// Total image pages reported by the listing.
    pub page_count: i32,
    /// Thumbnail width in pixels, or zero when absent.
    pub thumbnail_width: i32,
    /// Thumbnail height in pixels, or zero when absent.
    pub thumbnail_height: i32,
    /// Simplified language label when already derived.
    pub language: Option<String>,
    /// Favorite slot, with `-2` meaning not favorited.
    pub favorite_slot: i32,
    /// Favorite category display name when favorited.
    pub favorite_name: Option<String>,
    /// The user's favorite note.
    pub favorite_note: Option<String>,
}

#[cfg(feature = "testing")]
impl GalleryItemSummary {
    /// The listed gallery `gallery_id` that test fixtures vary with struct
    /// update syntax.
    #[must_use]
    pub fn sample(gallery_id: i64) -> Self {
        Self {
            gallery_id,
            title: "Title".to_owned(),
            token: "abcdef1234".to_owned(),
            title_japanese: None,
            thumbnail_key: String::new(),
            category: 0,
            posted: String::new(),
            uploader: None,
            disowned: false,
            rating: 4.5,
            rated: false,
            tags: Vec::new(),
            page_count: 0,
            thumbnail_width: 0,
            thumbnail_height: 0,
            language: None,
            favorite_slot: -2,
            favorite_name: None,
            favorite_note: None,
        }
    }
}

/// One cursor-based page of catalog results.
#[derive(Debug, Clone, PartialEq)]
pub struct GalleryPage {
    /// Cursor for the previous page, or `None` at the beginning.
    pub previous: Option<String>,
    /// Cursor for the next page, or `None` at the end.
    pub next: Option<String>,
    /// Gallery summaries in source order; empty means the page has no matches.
    pub items: Vec<GalleryItemSummary>,
}

/// The first gallery access token returned by the remote `gtoken` API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryToken {
    /// The token as sent, not validated: it may be empty. Callers must never log it.
    pub token: String,
}

/// How the image of one preview thumbnail is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryPreviewKind {
    /// A standalone preview image without sprite geometry.
    V1,
    /// A clipped region inside a preview sprite.
    V2,
}

/// One preview thumbnail.
///
/// For [`GalleryPreviewKind::V1`], the three geometry fields are `None`. For
/// [`GalleryPreviewKind::V2`], all three are populated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryPreview {
    /// Whether the URL is a standalone image or a sprite.
    pub kind: GalleryPreviewKind,
    /// Absolute preview image or sprite URL.
    pub url: String,
    /// Zero-based image position within the gallery, smaller than [`GalleryPreviewPage::total`].
    pub position: i32,
    /// Per-page access token, or an empty string for hash-based preview links.
    pub page_token: String,
    /// Horizontal sprite offset in pixels for V2 previews.
    pub offset_x: Option<i32>,
    /// Sprite clip width in pixels for V2 previews.
    pub clip_width: Option<i32>,
    /// Sprite clip height in pixels for V2 previews.
    pub clip_height: Option<i32>,
}

impl GalleryPreview {
    /// A [`GalleryPreviewKind::V1`] preview.
    #[must_use]
    pub fn v1(url: impl Into<String>, position: i32, page_token: impl Into<String>) -> Self {
        Self {
            kind: GalleryPreviewKind::V1,
            url: url.into(),
            position,
            page_token: page_token.into(),
            offset_x: None,
            clip_width: None,
            clip_height: None,
        }
    }

    /// A [`GalleryPreviewKind::V2`] preview.
    #[must_use]
    pub fn v2(
        url: impl Into<String>,
        position: i32,
        page_token: impl Into<String>,
        offset_x: i32,
        clip_width: i32,
        clip_height: i32,
    ) -> Self {
        Self {
            kind: GalleryPreviewKind::V2,
            url: url.into(),
            position,
            page_token: page_token.into(),
            offset_x: Some(offset_x),
            clip_width: Some(clip_width),
            clip_height: Some(clip_height),
        }
    }
}

/// A gallery's preview thumbnails and total image-page count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryPreviewPage {
    /// Non-empty preview thumbnails in source order.
    pub previews: Vec<GalleryPreview>,
    /// Total image pages reported by the gallery detail table.
    pub total: i32,
}

/// One gallery comment and what the current account may do with it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the DTO preserves independent remote interaction flags"
)]
pub struct GalleryComment {
    /// Comment identifier; zero is the uploader's comment.
    pub id: i64,
    /// Vote score.
    pub score: i32,
    /// Whether the current account may edit this comment.
    pub editable: bool,
    /// Whether the current account may cast an up-vote.
    pub can_vote_up: bool,
    /// Whether the current account has already cast an up-vote.
    pub voted_up: bool,
    /// Whether the current account may cast a down-vote.
    pub can_vote_down: bool,
    /// Whether the current account has already cast a down-vote.
    pub voted_down: bool,
    /// Whether the comment belongs to the gallery uploader.
    pub uploader: bool,
    /// Vote-state text.
    pub vote_state: Option<String>,
    /// UTC posting timestamp in milliseconds.
    pub posted_at: i64,
    /// Author display name.
    pub user: Option<String>,
    /// Inner HTML of the body as the site sends it, with underline spans rewritten to `<u>`.
    pub body_html: String,
    /// UTC last-edit timestamp in milliseconds, or zero when absent.
    pub last_edited_at: i64,
}

/// One response page of gallery comments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GalleryCommentsPage {
    /// Comments in source order; the list may be empty.
    pub comments: Vec<GalleryComment>,
    /// Whether the remote page exposes a control for loading older comments.
    pub has_more: bool,
}

/// One newer version linked from a gallery detail response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryVersionSummary {
    /// Gallery identifier.
    pub gallery_id: i64,
    /// Gallery access token.
    pub token: String,
    /// Title of the version link.
    pub title: String,
    /// Source-provided posting time text.
    pub posted: String,
}

/// Strength assigned to a gallery tag by the remote service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryTagPower {
    /// A normal-strength tag.
    Solid,
    /// A positively reinforced tag.
    Active,
    /// A weak tag.
    Weak,
}

/// Current account vote state for a gallery tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryTagVote {
    /// The current account has not voted on the tag.
    None,
    /// The current account voted the tag up.
    Up,
    /// The current account voted the tag down.
    Down,
}

/// One parsed gallery tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryTag {
    /// Display text with aliases removed.
    pub text: String,
    /// Remote tag strength.
    pub power: GalleryTagPower,
    /// Current account vote state.
    pub vote: GalleryTagVote,
}

/// Tags grouped under one source namespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryTagGroup {
    /// Namespace, such as `artist` or `language`.
    pub namespace: String,
    /// Tags in source order.
    pub tags: Vec<GalleryTag>,
}

/// Gallery tag groups returned after one remote tag-vote operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryTags {
    /// Updated groups in source order, including groups with no parsed tags.
    pub groups: Vec<GalleryTagGroup>,
}

/// Updated aggregate rating returned after one remote gallery-rating operation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GalleryRating {
    /// Average rating with `f32` precision.
    pub rating: f32,
    /// Number of ratings, not range-checked.
    pub rating_count: i32,
}

/// The metadata returned for one batch of gallery list entries.
#[derive(Debug, Clone, PartialEq)]
pub struct GalleryMetadataBatch {
    /// Metadata records in source order, including duplicate gallery identifiers.
    pub items: Vec<GalleryMetadataItem>,
}

/// The fields of one `gdata` metadata record.
#[derive(Debug, Clone, PartialEq)]
pub struct GalleryMetadataItem {
    /// Gallery identifier.
    pub gallery_id: i64,
    /// Primary title after known-entity decoding.
    pub title: String,
    /// Japanese title after known-entity decoding.
    pub title_japanese: String,
    /// Category bit, or the unknown bit for unmatched labels.
    pub category: i32,
    /// Thumbnail key with a recognized gallery host and optional `t/` removed.
    pub thumbnail_key: String,
    /// Uploader after known-entity decoding.
    pub uploader: Option<String>,
    /// Posting time in Unix seconds.
    pub posted: i64,
    /// Average rating.
    pub rating: f32,
    /// Simple tags, unchanged and in source order.
    pub tags: Vec<String>,
    /// Page count, not range-checked.
    pub page_count: i32,
    /// The newest version of the gallery, as the record names it.
    pub current: CurrentVersion,
}

/// Updated vote state returned after one remote comment-vote operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GalleryCommentVote {
    /// The vote state the server reports, not range-checked.
    pub vote: i32,
}

/// Favorite categories and one remote gallery page parsed from Favorites HTML.
#[derive(Debug, Clone, PartialEq)]
pub struct GalleryFavoritesPage {
    /// The names of the ten cloud categories, in order.
    pub categories: Vec<String>,
    /// The gallery count of each of [`Self::categories`].
    pub counts: Vec<i32>,
    /// The listed favorites.
    pub page: GalleryPage,
}

/// Rich metadata for the gallery-detail screen.
#[derive(Debug, Clone, PartialEq)]
pub struct GalleryDetail {
    /// The fields a gallery list also carries.
    pub gallery_info: GalleryItemSummary,
    /// Account API user identifier; `-1` represents an anonymous API context.
    pub api_uid: i64,
    /// Account API key when the source exposes one.
    pub api_key: Option<String>,
    /// Number of torrent options reported by the gallery.
    pub torrent_count: i32,
    /// Parent gallery URL when present.
    pub parent: Option<String>,
    /// Newer gallery versions in source order.
    pub newer_versions: Vec<GalleryVersionSummary>,
    /// Source-provided visibility label.
    pub visible: Option<String>,
    /// Source-provided language label before the simple form is derived.
    pub language: Option<String>,
    /// Source-provided file-size label.
    pub size: Option<String>,
    /// Number of times the gallery has been favorited.
    pub favorite_count: i32,
    /// Number of submitted gallery ratings.
    pub rating_count: i32,
}

/// Complete result of parsing one gallery-detail response.
#[derive(Debug, Clone, PartialEq)]
pub struct GalleryDetailPage {
    /// Rich gallery metadata.
    pub detail: GalleryDetail,
    /// Structured tag groups.
    pub tag_groups: Vec<GalleryTagGroup>,
    /// Parsed comments and pagination state.
    pub comments: GalleryCommentsPage,
    /// Parsed preview thumbnails and total-page count.
    pub previews: GalleryPreviewPage,
    /// Event-pane HTML, as [`NewsPage::event_html`].
    pub event_html: Option<String>,
}

/// The event pane of the News page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsPage {
    /// Inner HTML of the source `#eventpane`, or `None` when the pane is absent.
    ///
    /// An empty pane is `Some("")`.
    pub event_html: Option<String>,
}

/// Image-source metadata parsed from one reader page response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderPage {
    /// Resampled image URL used for the normal reader request.
    pub image_url: String,
    /// H@H bypass key appended when retrying a failed image request.
    pub skip_hath_key: Option<String>,
    /// Original-resolution image URL when the source exposes one.
    pub original_image_url: Option<String>,
    /// API show-page key reused by subsequent reader-page requests.
    pub show_key: Option<String>,
}

/// Page tokens parsed from one gallery multi-page-viewer response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpvTokens {
    /// Tokens in page-index order, including duplicates or empty source values.
    pub tokens: Vec<String>,
}

/// Image-request quota state displayed by the account dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageLimits {
    /// Number of image requests currently charged to the account.
    pub current: i32,
    /// Quota ceiling; `-1` means restricted, `0` unrestricted, and positive values are limits.
    pub maximum: i32,
    /// Gallery-Point cost of resetting the quota, or zero when reset is unavailable.
    pub reset_cost: i32,
}

/// Raw torrent key captured from the account home page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorrentKey {
    /// Source token captured without trimming or normalization.
    pub key: String,
}

/// Favorite-category names parsed from the remote user-configuration page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FavoriteCategories {
    /// Successfully matched and entity-decoded names in source order.
    pub names: Vec<String>,
}

mod transfers;

pub use transfers::{
    ArchiveDownloadTarget, ArchiveFunds, ArchiveListPage, ArchiveOption, TorrentEntry,
    TorrentListPage,
};

#[cfg(test)]
mod tests;
