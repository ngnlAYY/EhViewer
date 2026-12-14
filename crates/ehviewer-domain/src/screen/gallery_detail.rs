//! The gallery detail screen's load and toolbar: the original
//! `GalleryDetailScreen.kt`.
//!
//! The screen loads the gallery's page while it shows no detail and no
//! error: a cached page is recorded in the history and shown at once;
//! otherwise the page is fetched, cached, recorded and shown. A failed load
//! records the gallery the list gave, when there is one, and shows the
//! error; the error retries by clearing itself, which loads again. Each
//! detail shown preloads its previews when the setting asks for it.
//!
//! The toolbar shares the gallery's link and remembers it, so the clipboard
//! check does not offer it back. Adding a tag asks a guest to sign in
//! first, else asks for tags and votes them up together; no tag votes
//! nothing. A vote that worked caches and shows the tags the site answered
//! and says so; one that failed says why. Refresh forgets the cached page
//! and shows the gallery the list gave without an error, which loads the
//! page again. Clearing the image cache asks to confirm, clears it and says
//! so. "Open with other app" opens the link. Exporting needs a finished
//! download, else it says to download first; it asks for a document and,
//! with one picked and the download's directory known, writes the archive
//! and says so, or removes the document and says the export failed.
//!
//! A link to a page of the gallery offers, once the gallery shows, to read
//! from that page; reading opens the reader there.
//!
//! Every toolbar action but share and the browser needs the loaded page.
//! Nothing is kept between steps: each request carries the facts its step
//! reads. The gallery, the cache, the history, the dialogs and the site's
//! requests stay on Android.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "galleryDetailScreen";
/// The largest request accepted, in CBOR bytes: a request is a few flags.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid gallery detail request";

/// What happened, or what an effect Android ran found.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DetailAction {
    /// The screen may need its page: whether a detail is `shown`, whether
    /// an error is (`failed`) and whether the cache holds the page
    /// (`cached`).
    LoadAsked,
    /// The page was fetched: whether it `failed` and, if so, whether the
    /// list gave the gallery (`listed`).
    DetailFetched,
    /// A detail is shown; `preload` says whether the setting preloads
    /// previews.
    DetailShown,
    /// The error was tapped.
    RetryTapped,
    /// Share was picked.
    SharePicked,
    /// Add tag was picked: whether the page is `loaded` and, if so,
    /// whether the user is a `guest`.
    AddTagPicked,
    /// The tags dialog was confirmed; `empty` says whether no tag was
    /// added.
    TagsChosen,
    /// The tag vote ran; `failed` says whether it failed.
    TagsVoted,
    /// Refresh was picked.
    RefreshPicked,
    /// Clear image cache was picked; `loaded` says whether the page is.
    ClearCachePicked,
    /// Clearing the cache was confirmed.
    ClearConfirmed,
    /// Open with other app was picked.
    BrowserPicked,
    /// Export as archive was picked; `finished` says whether the gallery's
    /// download is finished.
    ExportPicked,
    /// The document picker closed: whether a document was `chosen` and
    /// whether the download's directory is known (`dirname`).
    DocumentPicked,
    /// The export ran; `failed` says whether it failed.
    ExportFinished,
    /// The gallery shows; `linked` says whether a link to one of its pages
    /// opened the screen.
    ContentShown,
    /// The offer to read from the linked page closed; `read` says whether
    /// it was taken.
    ReadFromAnswered,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Each flag is a fact only some actions carry."
)]
pub struct DetailRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: DetailAction,
    /// `loadAsked`: whether a detail is shown.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shown: bool,
    /// `loadAsked`: whether the cache holds the page.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cached: bool,
    /// `loadAsked`: whether an error is shown; `detailFetched`,
    /// `tagsVoted`, `exportFinished`: whether the step failed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
    /// `detailFetched` with `failed`: whether the list gave the gallery.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub listed: bool,
    /// `detailShown`: whether the setting preloads previews.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub preload: bool,
    /// `addTagPicked`, `clearCachePicked`: whether the page is loaded.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub loaded: bool,
    /// `addTagPicked` with `loaded`: whether the user is a guest.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guest: bool,
    /// `tagsChosen`: whether no tag was added.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub empty: bool,
    /// `exportPicked`: whether the download is finished.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub finished: bool,
    /// `documentPicked`: whether a document was chosen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chosen: bool,
    /// `documentPicked`: whether the download's directory is known.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dirname: bool,
    /// `contentShown`: whether a link to a page opened the screen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub linked: bool,
    /// `readFromAnswered`: whether the offer was taken.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub read: bool,
}

/// What Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DetailEffect {
    /// Fetch the gallery's page; report `detailFetched`.
    FetchDetail,
    /// Cache the page fetched or voted.
    CacheDetail,
    /// Record the page in the history.
    RecordHistory,
    /// Record the gallery the list gave in the history.
    RecordListed,
    /// Show the page.
    ShowDetail,
    /// Show the error the load gave.
    ShowError,
    /// Preload the page's previews.
    PreloadPreviews,
    /// Clear the error.
    ClearError,
    /// Share the gallery's link.
    ShareLink,
    /// Remember the link, so the clipboard check does not offer it.
    RememberLink,
    /// Say to sign in first.
    SaySignInFirst,
    /// Ask for tags; report `tagsChosen`.
    AskTags,
    /// Vote the tags up; report `tagsVoted`.
    VoteTags,
    /// Say the vote worked.
    SayVoted,
    /// Say why the vote failed.
    SayVoteFailed,
    /// Forget the cached page.
    ForgetCached,
    /// Show the gallery the list gave.
    ShowListed,
    /// Ask to confirm clearing the image cache; report `clearConfirmed`.
    ConfirmClear,
    /// Clear the gallery's image cache.
    ClearCache,
    /// Say the cache was cleared.
    SayCleared,
    /// Open the link in another app.
    OpenBrowser,
    /// Say to download the gallery first.
    SayDownloadFirst,
    /// Ask for a document to export to; report `documentPicked`.
    AskDocument,
    /// Write the archive to the document; report `exportFinished`.
    ExportArchive,
    /// Say the archive was exported.
    SayExported,
    /// Remove the document.
    DeleteDocument,
    /// Say the export failed.
    SayExportFailed,
    /// Offer to read from the linked page; report `readFromAnswered`.
    OfferReadFrom,
    /// Open the reader at the linked page.
    OpenReader,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetailPlan {
    /// What Android runs, in order.
    pub effects: Vec<DetailEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &DetailRequest) -> ApiEnvelope<DetailPlan> {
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
fn carries_only_its_facts(request: &DetailRequest) -> bool {
    use DetailAction::{
        AddTagPicked, ClearCachePicked, ContentShown, DetailFetched, DetailShown, DocumentPicked,
        ExportFinished, ExportPicked, LoadAsked, ReadFromAnswered, TagsChosen, TagsVoted,
    };
    let action = request.action;
    (action == LoadAsked || !(request.shown || request.cached))
        && (matches!(
            action,
            LoadAsked | DetailFetched | TagsVoted | ExportFinished
        ) || !request.failed)
        && ((action == DetailFetched && request.failed) || !request.listed)
        && (action == DetailShown || !request.preload)
        && (matches!(action, AddTagPicked | ClearCachePicked) || !request.loaded)
        && ((action == AddTagPicked && request.loaded) || !request.guest)
        && (action == TagsChosen || !request.empty)
        && (action == ExportPicked || !request.finished)
        && (action == DocumentPicked || !(request.chosen || request.dirname))
        && (action == ContentShown || !request.linked)
        && (action == ReadFromAnswered || !request.read)
}

fn plan(request: &DetailRequest) -> Option<DetailPlan> {
    use DetailAction as Action;
    use DetailEffect::{
        AskDocument, AskTags, CacheDetail, ClearCache, ClearError, ConfirmClear, DeleteDocument,
        ExportArchive, ForgetCached, OfferReadFrom, OpenBrowser, OpenReader, PreloadPreviews,
        RecordHistory, RecordListed, RememberLink, SayCleared, SayDownloadFirst, SayExportFailed,
        SayExported, SaySignInFirst, SayVoteFailed, SayVoted, ShareLink, ShowDetail, ShowError,
        ShowListed, VoteTags,
    };
    if request.version != API_VERSION || !carries_only_its_facts(request) {
        return None;
    }
    let effects = match request.action {
        Action::LoadAsked => load(request),
        Action::DetailFetched if request.failed => {
            let mut effects = Vec::with_capacity(2);
            if request.listed {
                effects.push(RecordListed);
            }
            effects.push(ShowError);
            effects
        }
        Action::DetailFetched => vec![CacheDetail, RecordHistory, ShowDetail],
        Action::DetailShown if request.preload => vec![PreloadPreviews],
        Action::RetryTapped => vec![ClearError],
        Action::SharePicked => vec![ShareLink, RememberLink],
        Action::AddTagPicked if request.guest => vec![SaySignInFirst],
        Action::AddTagPicked if request.loaded => vec![AskTags],
        Action::TagsChosen if !request.empty => vec![VoteTags],
        Action::TagsVoted if request.failed => vec![SayVoteFailed],
        Action::TagsVoted => vec![CacheDetail, ShowDetail, SayVoted],
        Action::RefreshPicked => vec![ForgetCached, ShowListed, ClearError],
        Action::ClearCachePicked if request.loaded => vec![ConfirmClear],
        Action::ClearConfirmed => vec![ClearCache, SayCleared],
        Action::BrowserPicked => vec![OpenBrowser],
        Action::ExportPicked if request.finished => vec![AskDocument],
        Action::ExportPicked => vec![SayDownloadFirst],
        Action::DocumentPicked if request.chosen && request.dirname => vec![ExportArchive],
        Action::ExportFinished if request.failed => vec![DeleteDocument, SayExportFailed],
        Action::ExportFinished => vec![SayExported],
        Action::ContentShown if request.linked => vec![OfferReadFrom],
        Action::ReadFromAnswered if request.read => vec![OpenReader],
        Action::DetailShown
        | Action::AddTagPicked
        | Action::TagsChosen
        | Action::ClearCachePicked
        | Action::DocumentPicked
        | Action::ContentShown
        | Action::ReadFromAnswered => Vec::new(),
    };
    Some(DetailPlan { effects })
}

/// `loadAsked`: nothing while a detail or an error shows; else the cached
/// page, or a fetch.
fn load(request: &DetailRequest) -> Vec<DetailEffect> {
    use DetailEffect::{FetchDetail, RecordHistory, ShowDetail};
    if request.shown || request.failed {
        Vec::new()
    } else if request.cached {
        vec![RecordHistory, ShowDetail]
    } else {
        vec![FetchDetail]
    }
}

#[cfg(test)]
mod tests;
