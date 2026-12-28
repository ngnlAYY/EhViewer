//! The surface Kotlin binds through `UniFFI`.
//!
//! The boundary is coarse: the UI reads one snapshot per change, sends its
//! inputs as calls and learns that something changed through a callback; only
//! an animated page of the reader is read frame by frame. Every value is a
//! typed record or enum.
//!
//! - [`Shell`] is the surface of the application root and tells its
//!   [`ShellListener`] what changed.
//! - A screen's surface follows [`Access`]: a handle object for one entry
//!   with a `snapshot` and its inputs, opened with the shell and the entry id
//!   of the stack. [`EntryActions`], [`EntrySearch`] and [`EntryAccount`] are
//!   the handles of the parts that several screens share.
//! - A snapshot that lists rows is read with the revision the caller holds and
//!   carries only the rows that changed since, described by a [`RowPatch`].

mod access;
mod appearance;
mod comments;
mod crash;
mod destination;
mod downloads;
mod entry_account;
mod entry_actions;
mod entry_search;
mod favorites;
mod gallery_detail;
mod gallery_list;
mod history;
mod images;
mod inner;
mod launch;
mod list_search;
mod progress;
mod reader;
mod rows;
mod settings;
mod shell;
mod sign_in;
mod site_page;
mod startup;
mod types;
mod update;
mod version_check;
mod web_view_sign_in;

#[cfg(test)]
mod probe;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod titles;

pub use access::Access;
pub use appearance::{Appearance, AppearanceListener, CategoryColor, DarkMode, ThemeSnapshot};
pub use comments::*;
pub use crash::record_crash;
pub use destination::{Destination, ListQuery};
pub use downloads::*;
pub use entry_account::EntryAccount;
pub use entry_actions::EntryActions;
pub use entry_search::EntrySearch;
pub use favorites::*;
pub use gallery_detail::*;
pub use gallery_list::*;
pub use history::{HistoryBody, HistoryDialog, HistoryScreen, HistorySnapshot};
pub use images::{
    ImageFailure, ImageListener, ImageLoader, ImageTicket, PixelBuffer, PixelSink, PreviewClip,
    PreviewKey, ThumbnailKey,
};
pub use list_search::*;
pub use progress::{ProgressScreen, ProgressSnapshot};
pub use reader::*;
pub use rows::{Held, RowPatch};
pub use settings::{
    AddFilterDialog, ChoiceEntry, DeleteFilterDialog, FilterEntry, FilterGroup, FilterMode,
    FilterModeEntry, FilterPage, FilterSnapshot, HelpDialog, LanguageEntry, LibraryEntry,
    LicensesPage, LicensesSnapshot, OtherButton, RowControl, RowId, SettingsDialog, SettingsKind,
    SettingsPage, SettingsRow, SettingsSnapshot, StyleSpan, StyledText, TextStyle,
};
pub use shell::Shell;
pub use sign_in::{PasswordIcon, SignInDialog, SignInScreen, SignInSnapshot, SignInTexts};
pub use site_page::{SitePageScreen, SitePageSnapshot};
pub use startup::{RootDialog, SnackbarSnapshot, ToastSnapshot};
pub use types::{
    DrawerDestination, DrawerEntry, DrawerSnapshot, Phase, PlatformFacts, RootSnapshot, SavedEntry,
    SavedStack, ShellListener, ShellSnapshot, StackEntry, UrlPrompt,
};
pub use update::{EntryUpdate, UpdateDialogSnapshot};
pub use version_check::VersionCheckSnapshot;
pub use web_view_sign_in::{PageArea, WebViewSignInScreen, WebViewSignInSnapshot};
