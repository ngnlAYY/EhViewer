//! The gallery actions every list shares: the original `CommonOperations.kt`.
//!
//! A long press offers the gallery's actions, in this order: read; delete
//! the download when the gallery is downloaded, else download it; remove it
//! from the favourites when it is a favourite, else add it; and move the
//! download to another label when it is downloaded. Reading records the
//! visit, then opens the reader. Adding or removing a favourite says
//! whether it worked once the change ran; a dismissed chooser says nothing.
//!
//! A download first asks for the notification permission where Android
//! asks for it, whatever the answer, then sorts the galleries into those
//! already in the download list and new ones. The ones already listed
//! resume. With no new gallery it only says the galleries were added;
//! otherwise it checks the default label (`ehviewer_domain::entry_actions`
//! decides): a usable default starts the new galleries in it, and a forced
//! download or one with no label to pick starts them without one, both then
//! saying so; else it asks for a
//! label, starts them in the one picked, remembers it as the default when
//! the box was checked or forgets the default when it was not, and says so.
//!
//! A favourite change asks where to put the gallery only when
//! `ehviewer_domain::entry_actions` says to, first loading the note of a cloud
//! favourite whose note is not loaded, then applies the slot and note picked;
//! otherwise it applies the slot that decided.
//!
//! A removal asks to confirm, with a box to delete the files too that
//! starts as last time; the box's state is remembered, then the download is
//! removed with its files when the box was checked. Several downloads are
//! removed together, and their files after them when the box was checked.
//!
//! A move asks for a label and moves the downloads to it; a gallery whose
//! download is gone by then stays as it is.
//!
//! Nothing is kept between steps: each request carries the facts its step
//! reads. The galleries, labels, settings and dialogs stay on Android.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "commonOperations";
/// The largest request accepted, in CBOR bytes: a request is a few flags.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid common operations request";

/// What happened, or what an effect Android ran found.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OperationsAction {
    /// A gallery was long-pressed: whether it is `downloaded` and whether
    /// it is `favorited`.
    MenuOpened,
    /// Read was picked.
    ReadPicked,
    /// Download was picked.
    DownloadPicked,
    /// Delete the download was picked.
    DeletePicked,
    /// Add to the favourites was picked.
    FavouritePicked,
    /// Remove from the favourites was picked.
    UnfavouritePicked,
    /// Move was picked.
    MovePicked,
    /// A favourite change from the menu ran: whether it was `adding` and
    /// whether it `failed`.
    FavouriteChanged,
    /// Galleries are to be downloaded; `notifications` says whether
    /// Android asks for the notification permission.
    DownloadRequested,
    /// The galleries were sorted: whether some are already listed
    /// (`existing`) and whether some are new (`added`).
    EntriesSorted,
    /// The default label was checked: whether the new galleries start
    /// without asking (`direct`) and, if so, whether in the default label
    /// (`useDefault`).
    LabelChecked,
    /// A label was picked; `remember` says whether the box was checked.
    LabelPicked,
    /// A favourite change was asked for: whether to ask where to put the
    /// gallery (`chooser`) and, if so, whether to load its note first
    /// (`fetchNote`).
    FavouriteRequested,
    /// A removal was asked for.
    RemoveRequested,
    /// The removal was confirmed: whether it removes several downloads
    /// (`range`) and, if so, whether the box to delete the files was
    /// checked (`removeFiles`).
    RemovalConfirmed,
    /// A move was asked for.
    MoveRequested,
    /// A label was chosen: whether several downloads move (`range`) and,
    /// for one, whether its download is still listed (`found`).
    LabelChosen,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Each flag is a fact only some actions carry."
)]
pub struct OperationsRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: OperationsAction,
    /// `menuOpened`: whether the gallery is downloaded.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub downloaded: bool,
    /// `menuOpened`: whether the gallery is a favourite.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub favorited: bool,
    /// `favouriteChanged`: whether the change added the gallery.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub adding: bool,
    /// `favouriteChanged`: whether the change failed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
    /// `downloadRequested`: whether Android asks for the notification
    /// permission.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub notifications: bool,
    /// `entriesSorted`: whether some galleries are already listed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub existing: bool,
    /// `entriesSorted`: whether some galleries are new.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub added: bool,
    /// `labelChecked`: whether the new galleries start without asking.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub direct: bool,
    /// `labelChecked` with `direct`: whether they start in the default
    /// label.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub use_default: bool,
    /// `labelPicked`: whether the box to remember the label was checked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub remember: bool,
    /// `favouriteRequested`: whether to ask where to put the gallery.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chooser: bool,
    /// `favouriteRequested` with `chooser`: whether to load the note
    /// first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fetch_note: bool,
    /// `removalConfirmed`, `labelChosen`: whether several downloads
    /// change.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub range: bool,
    /// `removalConfirmed` with `range`: whether the files go too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub remove_files: bool,
    /// `labelChosen` without `range`: whether the download is still
    /// listed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub found: bool,
}

/// What Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OperationsEffect {
    /// Offer to read the gallery.
    OfferRead,
    /// Offer to download it.
    OfferDownload,
    /// Offer to delete its download.
    OfferDelete,
    /// Offer to add it to the favourites.
    OfferFavourite,
    /// Offer to remove it from the favourites.
    OfferUnfavourite,
    /// Offer to move its download to another label.
    OfferMove,
    /// Show the actions offered, titled with the gallery; report the one
    /// picked.
    PickAction,
    /// Record the visit in the history.
    RecordVisit,
    /// Open the reader.
    OpenReader,
    /// Download the gallery: report `downloadRequested`.
    StartDownload,
    /// Remove its download: report `removeRequested`.
    RemoveDownload,
    /// Change its favourite: report `favouriteRequested`, then
    /// `favouriteChanged`.
    AddFavourite,
    /// Remove it from the favourites; report `favouriteChanged`.
    RemoveFavourite,
    /// Move its download: report `moveRequested`.
    MoveDownload,
    /// Say the gallery was added to the favourites.
    SayFavourited,
    /// Say it could not be added.
    SayFavouriteFailed,
    /// Say it was removed from the favourites.
    SayUnfavourited,
    /// Say it could not be removed.
    SayUnfavouriteFailed,
    /// Ask for the notification permission; go on whatever the answer.
    AskNotifications,
    /// Sort the galleries into listed and new ones; report `entriesSorted`.
    SortEntries,
    /// Resume the galleries already listed.
    ResumeExisting,
    /// Check the default label; report `labelChecked`.
    CheckLabel,
    /// Say the galleries were added to the download list.
    SayAdded,
    /// Start the new galleries in the default label.
    StartWithDefault,
    /// Start the new galleries without a label.
    StartUnlabelled,
    /// Ask for a label, with a box to remember it; report `labelPicked`.
    AskLabel,
    /// Start the new galleries in the label picked.
    StartWithPicked,
    /// Make the label picked the default.
    RememberLabel,
    /// Forget the default label.
    ForgetLabel,
    /// Load the gallery's note.
    FetchNote,
    /// Ask where to put the gallery, with its note.
    AskSlot,
    /// Apply the slot and note picked.
    ApplyPicked,
    /// Apply the slot that decided, without a note.
    ApplyChosen,
    /// Ask to confirm the removal; report `removalConfirmed`.
    ConfirmRemove,
    /// Remember whether the box to delete the files was checked.
    RememberRemoveFiles,
    /// Remove the download, with its files when the box was checked.
    DeleteDownload,
    /// Remove the downloads.
    DeleteRange,
    /// Delete the downloads' files.
    DeleteFiles,
    /// Ask for a label; report `labelChosen`.
    PickLabel,
    /// Move the downloads to the label chosen.
    ChangeLabel,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationsPlan {
    /// What Android runs, in order.
    pub effects: Vec<OperationsEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &OperationsRequest) -> ApiEnvelope<OperationsPlan> {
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
fn carries_only_its_facts(request: &OperationsRequest) -> bool {
    use OperationsAction::{
        DownloadRequested, EntriesSorted, FavouriteChanged, FavouriteRequested, LabelChecked,
        LabelChosen, LabelPicked, MenuOpened, RemovalConfirmed,
    };
    let action = request.action;
    (action == MenuOpened || !(request.downloaded || request.favorited))
        && (action == FavouriteChanged || !(request.adding || request.failed))
        && (action == DownloadRequested || !request.notifications)
        && (action == EntriesSorted || !(request.existing || request.added))
        && (action == LabelChecked || !request.direct)
        && (request.direct || !request.use_default)
        && (action == LabelPicked || !request.remember)
        && (action == FavouriteRequested || !request.chooser)
        && (request.chooser || !request.fetch_note)
        && (matches!(action, RemovalConfirmed | LabelChosen) || !request.range)
        && ((action == RemovalConfirmed && request.range) || !request.remove_files)
        && ((action == LabelChosen && !request.range) || !request.found)
}

fn plan(request: &OperationsRequest) -> Option<OperationsPlan> {
    use OperationsAction as Action;
    use OperationsEffect::{
        AddFavourite, AskLabel, ChangeLabel, ConfirmRemove, DeleteDownload, DeleteFiles,
        DeleteRange, ForgetLabel, MoveDownload, OpenReader, PickLabel, RecordVisit, RememberLabel,
        RememberRemoveFiles, RemoveDownload, RemoveFavourite, SayAdded, SayFavouriteFailed,
        SayFavourited, SayUnfavouriteFailed, SayUnfavourited, StartDownload, StartUnlabelled,
        StartWithDefault, StartWithPicked,
    };
    if request.version != API_VERSION || !carries_only_its_facts(request) {
        return None;
    }
    let effects = match request.action {
        Action::MenuOpened => menu(request),
        Action::ReadPicked => vec![RecordVisit, OpenReader],
        Action::DownloadPicked => vec![StartDownload],
        Action::DeletePicked => vec![RemoveDownload],
        Action::FavouritePicked => vec![AddFavourite],
        Action::UnfavouritePicked => vec![RemoveFavourite],
        Action::MovePicked => vec![MoveDownload],
        Action::FavouriteChanged => vec![match (request.adding, request.failed) {
            (true, false) => SayFavourited,
            (true, true) => SayFavouriteFailed,
            (false, false) => SayUnfavourited,
            (false, true) => SayUnfavouriteFailed,
        }],
        Action::DownloadRequested => download_requested(request),
        Action::EntriesSorted => entries_sorted(request),
        Action::LabelChecked if request.use_default => vec![StartWithDefault, SayAdded],
        Action::LabelChecked if request.direct => vec![StartUnlabelled, SayAdded],
        Action::LabelChecked => vec![AskLabel],
        Action::LabelPicked => vec![
            StartWithPicked,
            if request.remember {
                RememberLabel
            } else {
                ForgetLabel
            },
            SayAdded,
        ],
        Action::FavouriteRequested => favourite_requested(request),
        Action::RemoveRequested => vec![ConfirmRemove],
        Action::RemovalConfirmed if request.remove_files => {
            vec![RememberRemoveFiles, DeleteRange, DeleteFiles]
        }
        Action::RemovalConfirmed if request.range => vec![RememberRemoveFiles, DeleteRange],
        Action::RemovalConfirmed => vec![RememberRemoveFiles, DeleteDownload],
        Action::MoveRequested => vec![PickLabel],
        // A gallery whose download is gone stays as it is.
        Action::LabelChosen if !request.range && !request.found => Vec::new(),
        Action::LabelChosen => vec![ChangeLabel],
    };
    Some(OperationsPlan { effects })
}

/// The long-press menu.
fn menu(request: &OperationsRequest) -> Vec<OperationsEffect> {
    use OperationsEffect::{
        OfferDelete, OfferDownload, OfferFavourite, OfferMove, OfferRead, OfferUnfavourite,
        PickAction,
    };
    let mut effects = vec![
        OfferRead,
        if request.downloaded {
            OfferDelete
        } else {
            OfferDownload
        },
        if request.favorited {
            OfferUnfavourite
        } else {
            OfferFavourite
        },
    ];
    if request.downloaded {
        effects.push(OfferMove);
    }
    effects.push(PickAction);
    effects
}

/// The permission, then the sort.
fn download_requested(request: &OperationsRequest) -> Vec<OperationsEffect> {
    use OperationsEffect::{AskNotifications, SortEntries};
    let mut effects = Vec::with_capacity(2);
    if request.notifications {
        effects.push(AskNotifications);
    }
    effects.push(SortEntries);
    effects
}

/// The listed galleries resume; new ones need a label.
fn entries_sorted(request: &OperationsRequest) -> Vec<OperationsEffect> {
    use OperationsEffect::{CheckLabel, ResumeExisting, SayAdded};
    let mut effects = Vec::with_capacity(2);
    if request.existing {
        effects.push(ResumeExisting);
    }
    effects.push(if request.added { CheckLabel } else { SayAdded });
    effects
}

/// The chooser, with the note loaded first when asked.
fn favourite_requested(request: &OperationsRequest) -> Vec<OperationsEffect> {
    use OperationsEffect::{ApplyChosen, ApplyPicked, AskSlot, FetchNote};
    if !request.chooser {
        return vec![ApplyChosen];
    }
    let mut effects = Vec::with_capacity(3);
    if request.fetch_note {
        effects.push(FetchNote);
    }
    effects.extend([AskSlot, ApplyPicked]);
    effects
}

#[cfg(test)]
mod tests;
