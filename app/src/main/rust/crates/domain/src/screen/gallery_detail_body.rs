//! The gallery detail body's buttons, chips and rating: the original
//! `GalleryDetailContent.kt`.
//!
//! Read opens the reader where reading stopped once the page is loaded or
//! the gallery is downloaded. Download starts a download of the loaded
//! gallery, or asks to remove the download it has. The category chip lists
//! the category, unless the gallery is private or its category none or
//! unknown; the uploader chip lists the uploader's galleries, and its icon
//! asks to filter the uploader out, then remembers the filter and says so,
//! unless the uploader is missing or disowned. The information card shows
//! the loaded page's sheet. Rating asks a guest to sign in first, else asks
//! for a rating and sends it; a rating that worked keeps and shows the
//! site's answer and says so, one that failed says it failed.
//!
//! Nothing is kept between steps: each request carries the facts its step
//! reads. The gallery, the download, the filters, the dialogs and the site's
//! requests stay on Android.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};
use crate::gallery_rules::{CATEGORY_PRIVATE, CATEGORY_UNKNOWN};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "galleryDetailBody";
/// The largest request accepted, in CBOR bytes: a few flags, a category and
/// an uploader's name.
pub const MAX_REQUEST_BYTES: usize = 4096;
const INVALID_REQUEST: &str = "Invalid gallery detail body request";

/// The category the app gives a gallery with none, the home page's.
const CATEGORY_NONE: i32 = -1;
/// The uploader the site names for a gallery whose uploader left.
const DISOWNED: &str = "(Disowned)";

/// What happened, or what an effect Android ran found.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BodyAction {
    /// Read was tapped: whether the page is `loaded` and whether the
    /// gallery is `downloaded`.
    ReadTapped,
    /// Download was tapped: whether the page is `loaded` and, if so,
    /// whether the gallery is `downloaded`.
    DownloadTapped,
    /// The category chip was tapped, with the gallery's `category`.
    CategoryTapped,
    /// The uploader chip was tapped, with the gallery's `uploader`.
    UploaderTapped,
    /// The uploader chip's icon was tapped, with the gallery's `uploader`.
    BlockUploaderTapped,
    /// Filtering the uploader was confirmed.
    FilterConfirmed,
    /// The information card was tapped: whether the page is `loaded`.
    InfoTapped,
    /// The rating was tapped: whether the user is a `guest`.
    RateTapped,
    /// A rating was chosen.
    RatingChosen,
    /// The rating was sent: whether it `failed`.
    RateFinished,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Each flag is a fact only some actions carry."
)]
pub struct BodyRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: BodyAction,
    /// `readTapped`, `downloadTapped`, `infoTapped`: whether the page is
    /// loaded.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub loaded: bool,
    /// `readTapped`, `downloadTapped` with `loaded`: whether the gallery
    /// is downloaded.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub downloaded: bool,
    /// `categoryTapped`: the gallery's category.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<i32>,
    /// `uploaderTapped`, `blockUploaderTapped`: the gallery's uploader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uploader: Option<String>,
    /// `rateTapped`: whether the user is a guest.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guest: bool,
    /// `rateFinished`: whether the rating failed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
}

/// What Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BodyEffect {
    /// Open the reader where reading stopped.
    OpenReader,
    /// Start downloading the gallery.
    StartDownload,
    /// Ask to remove the gallery's download.
    ConfirmRemoveDownload,
    /// List the gallery's category.
    ListCategory,
    /// List the uploader's galleries.
    ListUploader,
    /// Ask to filter the uploader out; report `filterConfirmed`.
    ConfirmFilterUploader,
    /// Remember the uploader filter.
    RememberFilter,
    /// Say the filter was added.
    SayFilterAdded,
    /// Show the page's information sheet.
    ShowInfo,
    /// Say to sign in first.
    SaySignInFirst,
    /// Ask for a rating; report `ratingChosen`.
    AskRating,
    /// Send the rating; report `rateFinished`.
    RateGallery,
    /// Keep the site's new rating on the gallery.
    KeepRating,
    /// Show the new rating.
    ShowRating,
    /// Say the rating worked.
    SayRated,
    /// Say the rating failed.
    SayRateFailed,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyPlan {
    /// What Android runs, in order.
    pub effects: Vec<BodyEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &BodyRequest) -> ApiEnvelope<BodyPlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error(INVALID_REQUEST.to_owned()),
        ),
    }
}

/// Whether `request` carries only the facts its action reads.
fn carries_only_its_facts(request: &BodyRequest) -> bool {
    use BodyAction::{
        BlockUploaderTapped, CategoryTapped, DownloadTapped, InfoTapped, RateFinished, RateTapped,
        ReadTapped, UploaderTapped,
    };
    let action = request.action;
    (matches!(action, ReadTapped | DownloadTapped | InfoTapped) || !request.loaded)
        && (action == ReadTapped
            || (action == DownloadTapped && request.loaded)
            || !request.downloaded)
        && ((action == CategoryTapped) == request.category.is_some())
        && (matches!(action, UploaderTapped | BlockUploaderTapped) || request.uploader.is_none())
        && (action == RateTapped || !request.guest)
        && (action == RateFinished || !request.failed)
}

/// Whether the chip lists `category`: not a private gallery, nor one with
/// no or an unknown category.
const fn listed_category(category: i32) -> bool {
    !matches!(
        category,
        CATEGORY_NONE | CATEGORY_PRIVATE | CATEGORY_UNKNOWN
    )
}

/// Whether `uploader` names someone: present, not empty and not disowned.
fn named(uploader: Option<&str>) -> bool {
    uploader.is_some_and(|uploader| !uploader.is_empty() && uploader != DISOWNED)
}

fn plan(request: &BodyRequest) -> Option<BodyPlan> {
    use BodyAction as Action;
    use BodyEffect::{
        AskRating, ConfirmFilterUploader, ConfirmRemoveDownload, KeepRating, ListCategory,
        ListUploader, OpenReader, RateGallery, RememberFilter, SayFilterAdded, SayRateFailed,
        SayRated, SaySignInFirst, ShowInfo, ShowRating, StartDownload,
    };
    if request.version != API_VERSION || !carries_only_its_facts(request) {
        return None;
    }
    let uploader = named(request.uploader.as_deref());
    let effects = match request.action {
        Action::ReadTapped if request.loaded || request.downloaded => vec![OpenReader],
        Action::DownloadTapped if request.loaded && request.downloaded => {
            vec![ConfirmRemoveDownload]
        }
        Action::DownloadTapped if request.loaded => vec![StartDownload],
        Action::CategoryTapped if request.category.is_some_and(listed_category) => {
            vec![ListCategory]
        }
        Action::UploaderTapped if uploader => vec![ListUploader],
        Action::BlockUploaderTapped if uploader => vec![ConfirmFilterUploader],
        Action::FilterConfirmed => vec![RememberFilter, SayFilterAdded],
        Action::InfoTapped if request.loaded => vec![ShowInfo],
        Action::RateTapped if request.guest => vec![SaySignInFirst],
        Action::RateTapped => vec![AskRating],
        Action::RatingChosen => vec![RateGallery],
        Action::RateFinished if request.failed => vec![SayRateFailed],
        Action::RateFinished => vec![KeepRating, ShowRating, SayRated],
        Action::ReadTapped
        | Action::DownloadTapped
        | Action::CategoryTapped
        | Action::UploaderTapped
        | Action::BlockUploaderTapped
        | Action::InfoTapped => Vec::new(),
    };
    Some(BodyPlan { effects })
}

#[cfg(test)]
mod tests;
