//! The surface Kotlin binds through `UniFFI`.
//!
//! The boundary is coarse: the UI reads one snapshot per change, sends its
//! inputs as calls and learns that something changed through a callback; it
//! never calls per frame. Every value is a typed record or enum.
//!
//! - [`Shell`] starts the application's services and the navigator over them.
//!   It is the surface of the application root: its snapshot holds the back
//!   stack (each entry's id, typed destination and title), the drawer with
//!   its labels in the device's locale and the root's state, and its inputs
//!   are the drawer, Back, URLs and intents, the saved stack, the
//!   notification permission and the locale.
//! - [`ShellListener`] is told when the shell's snapshot differs from the one
//!   it was last told about. The navigator is pumped on the services' runtime,
//!   when its revision moves and when a screen's work delivers a result; every
//!   input pumps it too.
//! - [`Appearance`] reads the settings the theme takes (`ThemeSnapshot`) and
//!   [`category_colors`] lists the category badges.
//! - [`SitePageScreen`] is the handle of my tags and of the user configuration
//!   page: the page's state, the apply action and the area the `WebView`
//!   fills.
//! - [`ProgressScreen`] is the handle of the screen that resolves a link to a
//!   page of a gallery: the spinner or the error a tap retries.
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
mod intent;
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
mod web_view_sign_in;

#[cfg(test)]
mod probe;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod titles;

pub use access::Access;
pub use appearance::{
    Appearance, AppearanceListener, CategoryColor, DarkMode, ThemeSnapshot, category_colors,
};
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
pub use intent::ShellIntent;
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
    DrawerDestination, DrawerEntry, DrawerSnapshot, Notifications, Phase, PlatformFacts,
    RootSnapshot, SavedEntry, SavedStack, ShellListener, ShellSnapshot, StackEntry, UrlPrompt,
};
pub use web_view_sign_in::{PageArea, WebViewSignInScreen, WebViewSignInSnapshot};
