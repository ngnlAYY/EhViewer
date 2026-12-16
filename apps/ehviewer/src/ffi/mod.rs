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
//! - [`ShellListener`] is told when the snapshot or the view data of an entry
//!   changed. The navigator is pumped on the services' runtime, when its
//!   revision moves, when a screen's work delivers a result and at an idle
//!   interval for the sources that cannot wake it; every input pumps it too.
//! - [`Appearance`] reads the settings the theme takes (`ThemeSnapshot`) and
//!   [`category_colors`] lists the category badges.
//! - [`SitePageScreen`] is the handle of my tags and of the user configuration
//!   page: the page's state, the apply action and the area the `WebView`
//!   fills.
//! - [`ProgressScreen`] is the handle of the screen that resolves a link to a
//!   page of a gallery: the spinner or the error a tap retries.
//! - A screen's surface follows [`Access`]: a handle object for one entry
//!   with a `snapshot` and its inputs, found by the entry id of the stack.

mod access;
mod appearance;
mod comments;
mod destination;
mod downloads;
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
pub use destination::{Destination, ListQuery};
pub use downloads::*;
pub use favorites::*;
pub use gallery_detail::*;
pub use gallery_list::*;
pub use history::{HistoryBar, HistoryBody, HistoryDialog, HistoryScreen, HistorySnapshot};
pub use images::{
    DecodedImage, ImageFailure, ImageListener, ImageLoader, ImageTicket, PreviewClip, PreviewKey,
    ThumbnailKey,
};
pub use intent::ShellIntent;
pub use list_search::*;
pub use progress::{ProgressScreen, ProgressSnapshot};
pub use reader::*;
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
pub use web_view_sign_in::{PageArea, PageLoading, WebViewSignInScreen, WebViewSignInSnapshot};
