//! The gallery actions every list shares.
//!
//! A long press offers the gallery's actions, in this order: read; delete
//! the download when the gallery is downloaded, else download it; remove it
//! from the favourites when it is a favourite, else add it; and move the
//! download to another label when it is downloaded. Reading records the
//! visit, then opens the reader. Adding or removing a favourite says
//! whether it worked once the change ran; a dismissed chooser says nothing.
//!
//! A download first asks for the notification permission where the platform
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
//! Nothing is kept between steps: each action carries the facts its step
//! reads. The galleries, labels, settings and dialogs stay with the caller.

/// Where a favourite change goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Placement {
    /// The slot that decided; nothing is asked.
    Decided,
    /// Ask where to put the gallery.
    Ask {
        /// Whether to load the gallery's note first.
        fetch_note: bool,
    },
}

/// How the new galleries pick their label.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LabelStart {
    /// Ask for a label.
    Ask,
    /// Start without a label.
    Unlabelled,
    /// Start in the default label.
    Default,
}

/// What a removal removes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Removal {
    /// One download, with its files when the box was checked.
    One,
    /// Several downloads.
    Range {
        /// Whether the box to delete the files too was checked.
        remove_files: bool,
    },
}

/// What a label change moves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Moving {
    /// One download.
    One {
        /// Whether its download is still listed.
        found: bool,
    },
    /// Several downloads.
    Range,
}

/// What happened, or what an effect the caller ran found.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// A gallery was long-pressed.
    MenuOpened {
        /// Whether the gallery is downloaded.
        downloaded: bool,
        /// Whether the gallery is a favourite.
        favorited: bool,
    },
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
    /// A favourite change from the menu ran.
    FavouriteChanged {
        /// Whether the change added the gallery.
        adding: bool,
        /// Whether the change failed.
        failed: bool,
    },
    /// Galleries are to be downloaded.
    DownloadRequested {
        /// Whether the platform asks for the notification permission.
        notifications: bool,
    },
    /// The galleries were sorted.
    EntriesSorted {
        /// Whether some galleries are already listed.
        existing: bool,
        /// Whether some galleries are new.
        added: bool,
    },
    /// The default label was checked.
    LabelChecked(LabelStart),
    /// A label was picked.
    LabelPicked {
        /// Whether the box to remember the label was checked.
        remember: bool,
    },
    /// A favourite change was asked for.
    FavouriteRequested(Placement),
    /// A removal was asked for.
    RemoveRequested,
    /// The removal was confirmed.
    RemovalConfirmed(Removal),
    /// A move was asked for.
    MoveRequested,
    /// A label was chosen.
    LabelChosen(Moving),
}

/// What the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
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
    /// Download the gallery: report `DownloadRequested`.
    StartDownload,
    /// Remove its download: report `RemoveRequested`.
    RemoveDownload,
    /// Change its favourite: report `FavouriteRequested`, then
    /// `FavouriteChanged`.
    AddFavourite,
    /// Remove it from the favourites; report `FavouriteChanged`.
    RemoveFavourite,
    /// Move its download: report `MoveRequested`.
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
    /// Sort the galleries into listed and new ones; report `EntriesSorted`.
    SortEntries,
    /// Resume the galleries already listed.
    ResumeExisting,
    /// Check the default label; report `LabelChecked`.
    CheckLabel,
    /// Say the galleries were added to the download list.
    SayAdded,
    /// Start the new galleries in the default label.
    StartWithDefault,
    /// Start the new galleries without a label.
    StartUnlabelled,
    /// Ask for a label, with a box to remember it; report `LabelPicked`.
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
    /// Ask to confirm the removal; report `RemovalConfirmed`.
    ConfirmRemove,
    /// Remember whether the box to delete the files was checked.
    RememberRemoveFiles,
    /// Remove the download, with its files when the box was checked.
    DeleteDownload,
    /// Remove the downloads.
    DeleteRange,
    /// Delete the downloads' files.
    DeleteFiles,
    /// Ask for a label; report `LabelChosen`.
    PickLabel,
    /// Move the downloads to the label chosen.
    ChangeLabel,
}

/// The effects the caller runs for one action, in order.
#[must_use]
pub fn update(action: Action) -> Vec<Effect> {
    use Effect::{
        AddFavourite, AskLabel, ChangeLabel, ConfirmRemove, DeleteDownload, DeleteFiles,
        DeleteRange, ForgetLabel, MoveDownload, OpenReader, PickLabel, RecordVisit, RememberLabel,
        RememberRemoveFiles, RemoveDownload, RemoveFavourite, SayAdded, SayFavouriteFailed,
        SayFavourited, SayUnfavouriteFailed, SayUnfavourited, StartDownload, StartUnlabelled,
        StartWithDefault, StartWithPicked,
    };
    match action {
        Action::MenuOpened {
            downloaded,
            favorited,
        } => menu(downloaded, favorited),
        Action::ReadPicked => vec![RecordVisit, OpenReader],
        Action::DownloadPicked => vec![StartDownload],
        Action::DeletePicked => vec![RemoveDownload],
        Action::FavouritePicked => vec![AddFavourite],
        Action::UnfavouritePicked => vec![RemoveFavourite],
        Action::MovePicked => vec![MoveDownload],
        Action::FavouriteChanged { adding, failed } => vec![match (adding, failed) {
            (true, false) => SayFavourited,
            (true, true) => SayFavouriteFailed,
            (false, false) => SayUnfavourited,
            (false, true) => SayUnfavouriteFailed,
        }],
        Action::DownloadRequested { notifications } => download_requested(notifications),
        Action::EntriesSorted { existing, added } => entries_sorted(existing, added),
        Action::LabelChecked(LabelStart::Default) => vec![StartWithDefault, SayAdded],
        Action::LabelChecked(LabelStart::Unlabelled) => vec![StartUnlabelled, SayAdded],
        Action::LabelChecked(LabelStart::Ask) => vec![AskLabel],
        Action::LabelPicked { remember } => vec![
            StartWithPicked,
            if remember { RememberLabel } else { ForgetLabel },
            SayAdded,
        ],
        Action::FavouriteRequested(placement) => favourite_requested(placement),
        Action::RemoveRequested => vec![ConfirmRemove],
        Action::RemovalConfirmed(Removal::Range { remove_files: true }) => {
            vec![RememberRemoveFiles, DeleteRange, DeleteFiles]
        }
        Action::RemovalConfirmed(Removal::Range {
            remove_files: false,
        }) => {
            vec![RememberRemoveFiles, DeleteRange]
        }
        Action::RemovalConfirmed(Removal::One) => vec![RememberRemoveFiles, DeleteDownload],
        Action::MoveRequested => vec![PickLabel],
        // A gallery whose download is gone stays as it is.
        Action::LabelChosen(Moving::One { found: false }) => Vec::new(),
        Action::LabelChosen(Moving::One { found: true } | Moving::Range) => vec![ChangeLabel],
    }
}

/// The long-press menu.
fn menu(downloaded: bool, favorited: bool) -> Vec<Effect> {
    use Effect::{
        OfferDelete, OfferDownload, OfferFavourite, OfferMove, OfferRead, OfferUnfavourite,
        PickAction,
    };
    let mut effects = vec![
        OfferRead,
        if downloaded {
            OfferDelete
        } else {
            OfferDownload
        },
        if favorited {
            OfferUnfavourite
        } else {
            OfferFavourite
        },
    ];
    if downloaded {
        effects.push(OfferMove);
    }
    effects.push(PickAction);
    effects
}

/// The permission, then the sort.
fn download_requested(notifications: bool) -> Vec<Effect> {
    use Effect::{AskNotifications, SortEntries};
    let mut effects = Vec::with_capacity(2);
    if notifications {
        effects.push(AskNotifications);
    }
    effects.push(SortEntries);
    effects
}

/// The listed galleries resume; new ones need a label.
fn entries_sorted(existing: bool, added: bool) -> Vec<Effect> {
    use Effect::{CheckLabel, ResumeExisting, SayAdded};
    let mut effects = Vec::with_capacity(2);
    if existing {
        effects.push(ResumeExisting);
    }
    effects.push(if added { CheckLabel } else { SayAdded });
    effects
}

/// The chooser, with the note loaded first when asked.
fn favourite_requested(placement: Placement) -> Vec<Effect> {
    use Effect::{ApplyChosen, ApplyPicked, AskSlot, FetchNote};
    let Placement::Ask { fetch_note } = placement else {
        return vec![ApplyChosen];
    };
    let mut effects = Vec::with_capacity(3);
    if fetch_note {
        effects.push(FetchNote);
    }
    effects.extend([AskSlot, ApplyPicked]);
    effects
}

#[cfg(test)]
mod tests;
