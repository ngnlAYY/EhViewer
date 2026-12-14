//! A reader page's actions: the original `PageActions.kt`.
//!
//! Sharing or copying a page first copies it to the shared temporary
//! directory; without a copy it says the image cannot be saved. A share
//! opens the chooser, with the gallery's address when the page has one, and
//! says no app can take it when none can. A copy puts the page on the
//! clipboard, and says so only before Android 13, which says it itself.
//!
//! Saving a page asks for storage access before Android 10, then names the
//! image and adds it to the pictures directory: pending until written on
//! Android 10 and later, in a directory it prepares before. A page that
//! could not be written is removed again and says it cannot be saved, and
//! then, as the original did, that it was saved. Saving to a document names
//! the image, opens the document picker and writes the page to the picked
//! document, saying where without checking the write, as the original did;
//! a dismissed picker does nothing, and a failure says no app can take it.
//!
//! Nothing is kept between steps: each request carries the facts its step
//! reads, and the page, its file and the paths stay on Android.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "pageActions";
/// The largest request accepted, in CBOR bytes: a version, an action and a
/// few flags.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid page actions request";

/// What happened to a page's action, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PageActionsAction {
    /// The sheet's share item.
    ShareTapped,
    /// The page was copied for a share: `provided`, and whether it has a
    /// `gallery`.
    ShareImageProvided,
    /// The chooser could not start: no app can take the page.
    ChooserMissing,
    /// The sheet's copy item.
    CopyTapped,
    /// The page was copied for the clipboard: `provided`, and whether
    /// Android is older than 13 (`announce`).
    CopyImageProvided,
    /// The sheet's save item, with whether Android is 10 or later
    /// (`scoped`).
    SaveTapped,
    /// Storage access was answered, with `granted`.
    PermissionAnswered,
    /// The page was named for the pictures directory: `named`, with
    /// `scoped`.
    ImageNamed,
    /// The pictures directory was prepared, with `ready`.
    PicturesDirectoryPrepared,
    /// The image was added to the pictures directory: `inserted`, with
    /// `scoped`.
    ImageInserted,
    /// The page was written to the added image: `written`, with `scoped`.
    ImageWritten,
    /// The sheet's save-to item.
    SaveToTapped,
    /// The page was named for a document, with `named`.
    DocumentNamed,
    /// The document picker closed, with whether it returned a document
    /// (`picked`).
    DocumentPicked,
    /// Picking or writing the document failed.
    SaveToFailed,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Each flag is a fact only some actions carry."
)]
pub struct PageActionsRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: PageActionsAction,
    /// `shareImageProvided`, `copyImageProvided`: whether the page was
    /// copied.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub provided: bool,
    /// `shareImageProvided`: whether the page belongs to a gallery.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gallery: bool,
    /// `copyImageProvided`: whether Android is older than 13.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub announce: bool,
    /// `saveTapped`, `imageNamed`, `imageInserted`, `imageWritten`:
    /// whether Android is 10 or later.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scoped: bool,
    /// `permissionAnswered`: whether storage access was granted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub granted: bool,
    /// `imageNamed`, `documentNamed`: whether the page has a name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub named: bool,
    /// `picturesDirectoryPrepared`: whether the directory is ready.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ready: bool,
    /// `imageInserted`: whether the image was added.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inserted: bool,
    /// `imageWritten`: whether the page was written.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub written: bool,
    /// `documentPicked`: whether the picker returned a document.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub picked: bool,
}

/// What Android runs.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PageActionsEffectKind {
    /// Copy the page to the shared temporary directory; report
    /// `shareImageProvided` or `copyImageProvided`.
    ProvideImage,
    /// Open the chooser for the copy, with the gallery's address when
    /// `galleryUrl`; report `chooserMissing` when no app can take it.
    Share,
    /// Put the copy on the clipboard.
    CopyToClipboard,
    /// Say the image was copied.
    ShowCopied,
    /// Say the image cannot be saved.
    ShowCannotSave,
    /// Say no app can take the image.
    ShowNoActivity,
    /// Ask for storage access; report `permissionAnswered`.
    RequestStoragePermission,
    /// Say storage access was denied.
    ShowPermissionDenied,
    /// Name the page; report `imageNamed` or `documentNamed`.
    NameImage,
    /// Prepare the pictures directory; report `picturesDirectoryPrepared`.
    PreparePicturesDirectory,
    /// Add the image to the pictures directory, `pending` until written;
    /// report `imageInserted`.
    InsertImage,
    /// Write the page to the added image; report `imageWritten`.
    WriteImage,
    /// Remove the added image.
    DeleteImage,
    /// Publish the written image.
    PublishImage,
    /// Say where the image was saved.
    ShowSaved,
    /// Open the document picker; report `documentPicked`, or
    /// `saveToFailed`.
    PickDocument,
    /// Write the page to the picked document.
    WriteDocument,
}

/// One effect.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageActionsEffect {
    /// What to run.
    pub kind: PageActionsEffectKind,
    /// `share`: whether the gallery's address goes with the image.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gallery_url: bool,
    /// `insertImage`: whether the image stays pending until written.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pending: bool,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageActionsPlan {
    /// What Android runs, in order.
    pub effects: Vec<PageActionsEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &PageActionsRequest) -> ApiEnvelope<PageActionsPlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error(INVALID_REQUEST.to_owned()),
        ),
    }
}

/// An effect without flags.
const fn effect(kind: PageActionsEffectKind) -> PageActionsEffect {
    PageActionsEffect {
        kind,
        gallery_url: false,
        pending: false,
    }
}

/// Whether `request` carries only the flags its action reads.
const fn carries_only_its_flags(request: &PageActionsRequest) -> bool {
    use PageActionsAction::{
        CopyImageProvided, DocumentNamed, DocumentPicked, ImageInserted, ImageNamed, ImageWritten,
        PermissionAnswered, PicturesDirectoryPrepared, SaveTapped, ShareImageProvided,
    };
    let action = request.action;
    (matches!(action, ShareImageProvided | CopyImageProvided) || !request.provided)
        && (matches!(action, ShareImageProvided) || !request.gallery)
        && (matches!(action, CopyImageProvided) || !request.announce)
        && (matches!(
            action,
            SaveTapped | ImageNamed | ImageInserted | ImageWritten
        ) || !request.scoped)
        && (matches!(action, PermissionAnswered) || !request.granted)
        && (matches!(action, ImageNamed | DocumentNamed) || !request.named)
        && (matches!(action, PicturesDirectoryPrepared) || !request.ready)
        && (matches!(action, ImageInserted) || !request.inserted)
        && (matches!(action, ImageWritten) || !request.written)
        && (matches!(action, DocumentPicked) || !request.picked)
}

fn plan(request: &PageActionsRequest) -> Option<PageActionsPlan> {
    use PageActionsAction as Action;
    use PageActionsEffectKind::{
        CopyToClipboard, DeleteImage, InsertImage, NameImage, PickDocument,
        PreparePicturesDirectory, ProvideImage, PublishImage, RequestStoragePermission, Share,
        ShowCannotSave, ShowCopied, ShowNoActivity, ShowPermissionDenied, ShowSaved, WriteDocument,
        WriteImage,
    };
    if request.version != API_VERSION || !carries_only_its_flags(request) {
        return None;
    }
    let effects = match request.action {
        Action::ShareTapped | Action::CopyTapped => vec![effect(ProvideImage)],
        Action::ShareImageProvided if request.provided => vec![PageActionsEffect {
            gallery_url: request.gallery,
            ..effect(Share)
        }],
        Action::CopyImageProvided if request.provided => {
            let mut effects = vec![effect(CopyToClipboard)];
            if request.announce {
                effects.push(effect(ShowCopied));
            }
            effects
        }
        Action::ChooserMissing | Action::SaveToFailed => vec![effect(ShowNoActivity)],
        Action::SaveTapped if request.scoped => vec![effect(NameImage)],
        Action::SaveTapped => vec![effect(RequestStoragePermission)],
        Action::PermissionAnswered if request.granted => vec![effect(NameImage)],
        Action::PermissionAnswered => vec![effect(ShowPermissionDenied)],
        Action::ImageNamed if request.named && request.scoped => vec![PageActionsEffect {
            pending: true,
            ..effect(InsertImage)
        }],
        Action::ImageNamed if request.named => vec![effect(PreparePicturesDirectory)],
        Action::PicturesDirectoryPrepared if request.ready => vec![effect(InsertImage)],
        Action::ImageInserted if request.inserted => vec![effect(WriteImage)],
        Action::ImageWritten if !request.written => vec![
            effect(DeleteImage),
            effect(ShowCannotSave),
            effect(ShowSaved),
        ],
        Action::ImageWritten if request.scoped => vec![effect(PublishImage), effect(ShowSaved)],
        Action::ImageWritten => vec![effect(ShowSaved)],
        Action::SaveToTapped => vec![effect(NameImage)],
        Action::DocumentNamed if request.named => vec![effect(PickDocument)],
        Action::DocumentPicked if request.picked => {
            vec![effect(WriteDocument), effect(ShowSaved)]
        }
        Action::DocumentPicked => vec![],
        // A step that did not happen ends the action, as it ended the original's.
        Action::ShareImageProvided
        | Action::CopyImageProvided
        | Action::ImageNamed
        | Action::PicturesDirectoryPrepared
        | Action::ImageInserted
        | Action::DocumentNamed => vec![effect(ShowCannotSave)],
    };
    Some(PageActionsPlan { effects })
}

#[cfg(test)]
mod tests;
