//! The download settings screen's location chooser.
//!
//! The location row first removes the default download directory if it is
//! empty. When it is kept, as it holds files, a warning offers a new
//! location, or a reset to the default directory if the location is
//! elsewhere; otherwise the system picker opens. Without a picker, a platform
//! older than Android 10 may ask for storage access and use the app directory
//! on external storage; anything else says the location is unavailable. A
//! picked tree becomes the location once it proves a writable directory,
//! and says the location is unavailable if not; a dismissed picker changes
//! nothing.
//!
//! The other rows are preferences that `Settings` backs. Nothing is kept
//! between steps: each action carries the facts its step reads.

/// What happened on the screen, or to an effect the caller ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The download location row.
    LocationTapped,
    /// The default directory was removed if empty.
    DefaultDirectoryCleared {
        /// Whether the default directory is kept because it holds files.
        kept: bool,
        /// Whether the location is the default directory.
        at_default: bool,
    },
    /// The warning's "pick a new location".
    NewLocationChosen,
    /// The warning's other button.
    WarningCancelled {
        /// Whether the location is the default directory.
        at_default: bool,
    },
    /// No system picker exists.
    PickerMissing {
        /// Whether the platform is older than Android 10.
        old_platform: bool,
    },
    /// The storage permission was answered.
    PermissionAnswered {
        /// Whether storage access was granted.
        granted: bool,
    },
    /// Using the app directory ended.
    AppDirectoryUsed {
        /// Whether the directory became the location.
        succeeded: bool,
    },
    /// The picker closed.
    TreePicked {
        /// Whether the picker returned a tree.
        picked: bool,
    },
    /// Using the picked tree ended.
    TreeUsed {
        /// Whether the tree became the location.
        succeeded: bool,
    },
}

/// What the caller runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Remove the default directory if it is empty; report
    /// `DefaultDirectoryCleared`.
    ClearDefaultDirectory,
    /// Warn that the default directory is not empty, offering a reset when
    /// `reset`; report `NewLocationChosen` or `WarningCancelled`.
    WarnNotEmpty {
        /// Whether the warning offers a reset.
        reset: bool,
    },
    /// Open the system picker; report `PickerMissing` without one, and
    /// `TreePicked` when it closes.
    PickDirectory,
    /// Ask for storage access; report `PermissionAnswered`.
    RequestStoragePermission,
    /// Make the app directory on external storage the location; report
    /// `AppDirectoryUsed`.
    UseAppDirectory,
    /// Make the picked tree the location; report `TreeUsed`.
    UseTree,
    /// Release the persisted document permissions.
    ReleasePermissions,
    /// Make the default directory the location.
    UseDefaultDirectory,
    /// Say the download location is unavailable.
    ShowCannotGetLocation,
}

/// The effects the caller runs for one action, in order.
#[must_use]
pub fn update(action: Action) -> Vec<Effect> {
    use Effect::{
        ClearDefaultDirectory, PickDirectory, ReleasePermissions, RequestStoragePermission,
        ShowCannotGetLocation, UseAppDirectory, UseDefaultDirectory, UseTree, WarnNotEmpty,
    };
    // A step that did not work says the location is unavailable.
    let otherwise_unavailable = |worked: bool, next: Vec<Effect>| {
        if worked {
            next
        } else {
            vec![ShowCannotGetLocation]
        }
    };
    match action {
        Action::LocationTapped => vec![ClearDefaultDirectory],
        // The reset is offered only away from the default.
        Action::DefaultDirectoryCleared {
            kept: true,
            at_default,
        } => vec![WarnNotEmpty { reset: !at_default }],
        Action::DefaultDirectoryCleared { kept: false, .. } | Action::NewLocationChosen => {
            vec![PickDirectory]
        }
        Action::WarningCancelled { at_default: false } => {
            vec![ReleasePermissions, UseDefaultDirectory]
        }
        // Only an older platform falls back to the app directory.
        Action::PickerMissing { old_platform } => {
            otherwise_unavailable(old_platform, vec![RequestStoragePermission])
        }
        Action::PermissionAnswered { granted } => {
            otherwise_unavailable(granted, vec![UseAppDirectory])
        }
        Action::AppDirectoryUsed { succeeded } | Action::TreeUsed { succeeded } => {
            otherwise_unavailable(succeeded, vec![])
        }
        Action::TreePicked { picked: true } => vec![UseTree],
        Action::WarningCancelled { at_default: true } | Action::TreePicked { picked: false } => {
            vec![]
        }
    }
}

#[cfg(test)]
mod tests;
