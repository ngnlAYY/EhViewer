//! A reader page's actions: share, copy, save and save to a document.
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
//! then that it was saved. Saving to a document names the image, opens the
//! document picker and writes the page to the picked document, saying where
//! without checking the write; a dismissed picker does nothing, and a failure
//! says no app can take it.
//!
//! Nothing is kept between steps: each action carries the facts its step
//! reads, and the page, its file and the paths stay with the caller.

/// What happened to a page's action, or to an effect the caller ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The sheet's share item.
    ShareTapped,
    /// The page was copied for a share.
    ShareImageProvided {
        /// Whether the page was copied.
        provided: bool,
        /// Whether the page belongs to a gallery.
        gallery: bool,
    },
    /// The chooser could not start: no app can take the page.
    ChooserMissing,
    /// The sheet's copy item.
    CopyTapped,
    /// The page was copied for the clipboard.
    CopyImageProvided {
        /// Whether the page was copied.
        provided: bool,
        /// Whether the platform is older than Android 13 and so does not
        /// announce the copy itself.
        announce: bool,
    },
    /// The sheet's save item.
    SaveTapped {
        /// Whether the platform is Android 10 or later.
        scoped: bool,
    },
    /// Storage access was answered.
    PermissionAnswered {
        /// Whether storage access was granted.
        granted: bool,
    },
    /// The page was named for the pictures directory.
    ImageNamed {
        /// Whether the page has a name.
        named: bool,
        /// Whether the platform is Android 10 or later.
        scoped: bool,
    },
    /// The pictures directory was prepared.
    PicturesDirectoryPrepared {
        /// Whether the directory is ready.
        ready: bool,
    },
    /// The image was added to the pictures directory.
    ImageInserted {
        /// Whether the image was added.
        inserted: bool,
    },
    /// The page was written to the added image.
    ImageWritten {
        /// Whether the page was written.
        written: bool,
        /// Whether the platform is Android 10 or later.
        scoped: bool,
    },
    /// The sheet's save-to item.
    SaveToTapped,
    /// The page was named for a document.
    DocumentNamed {
        /// Whether the page has a name.
        named: bool,
    },
    /// The document picker closed.
    DocumentPicked {
        /// Whether it returned a document.
        picked: bool,
    },
    /// Picking or writing the document failed.
    SaveToFailed,
}

/// What the caller runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Copy the page to the shared temporary directory; report
    /// `ShareImageProvided` or `CopyImageProvided`.
    ProvideImage,
    /// Open the chooser for the copy; report `ChooserMissing` when no app
    /// can take it.
    Share {
        /// Whether the gallery's address goes with the image.
        gallery_url: bool,
    },
    /// Put the copy on the clipboard.
    CopyToClipboard,
    /// Say the image was copied.
    ShowCopied,
    /// Say the image cannot be saved.
    ShowCannotSave,
    /// Say no app can take the image.
    ShowNoActivity,
    /// Ask for storage access; report `PermissionAnswered`.
    RequestStoragePermission,
    /// Say storage access was denied.
    ShowPermissionDenied,
    /// Name the page; report `ImageNamed` or `DocumentNamed`.
    NameImage,
    /// Prepare the pictures directory; report `PicturesDirectoryPrepared`.
    PreparePicturesDirectory,
    /// Add the image to the pictures directory; report `ImageInserted`.
    InsertImage {
        /// Whether the image stays pending until written.
        pending: bool,
    },
    /// Write the page to the added image; report `ImageWritten`.
    WriteImage,
    /// Remove the added image.
    DeleteImage,
    /// Publish the written image.
    PublishImage,
    /// Say where the image was saved.
    ShowSaved,
    /// Open the document picker; report `DocumentPicked`, or
    /// `SaveToFailed`.
    PickDocument,
    /// Write the page to the picked document.
    WriteDocument,
}

/// The effects the caller runs for one action, in order.
#[must_use]
pub fn update(action: Action) -> Vec<Effect> {
    use Effect::{
        CopyToClipboard, DeleteImage, InsertImage, NameImage, PickDocument,
        PreparePicturesDirectory, ProvideImage, PublishImage, RequestStoragePermission, Share,
        ShowCannotSave, ShowCopied, ShowNoActivity, ShowPermissionDenied, ShowSaved, WriteDocument,
        WriteImage,
    };
    match action {
        Action::ShareTapped | Action::CopyTapped => vec![ProvideImage],
        Action::ShareImageProvided {
            provided: true,
            gallery,
        } => vec![Share {
            gallery_url: gallery,
        }],
        Action::CopyImageProvided {
            provided: true,
            announce,
        } => {
            let mut effects = vec![CopyToClipboard];
            if announce {
                effects.push(ShowCopied);
            }
            effects
        }
        Action::ChooserMissing | Action::SaveToFailed => vec![ShowNoActivity],
        Action::SaveTapped { scoped: true } | Action::PermissionAnswered { granted: true } => {
            vec![NameImage]
        }
        Action::SaveTapped { scoped: false } => vec![RequestStoragePermission],
        Action::PermissionAnswered { granted: false } => vec![ShowPermissionDenied],
        Action::ImageNamed {
            named: true,
            scoped: true,
        } => vec![InsertImage { pending: true }],
        Action::ImageNamed {
            named: true,
            scoped: false,
        } => vec![PreparePicturesDirectory],
        Action::PicturesDirectoryPrepared { ready: true } => {
            vec![InsertImage { pending: false }]
        }
        Action::ImageInserted { inserted: true } => vec![WriteImage],
        Action::ImageWritten { written: false, .. } => {
            vec![DeleteImage, ShowCannotSave, ShowSaved]
        }
        Action::ImageWritten { scoped: true, .. } => vec![PublishImage, ShowSaved],
        Action::ImageWritten { scoped: false, .. } => vec![ShowSaved],
        Action::SaveToTapped => vec![NameImage],
        Action::DocumentNamed { named: true } => vec![PickDocument],
        Action::DocumentPicked { picked: true } => vec![WriteDocument, ShowSaved],
        Action::DocumentPicked { picked: false } => vec![],
        // A step that did not happen ends the action.
        Action::ShareImageProvided { .. }
        | Action::CopyImageProvided { .. }
        | Action::ImageNamed { .. }
        | Action::PicturesDirectoryPrepared { .. }
        | Action::ImageInserted { .. }
        | Action::DocumentNamed { .. } => vec![ShowCannotSave],
    }
}

#[cfg(test)]
mod tests;
