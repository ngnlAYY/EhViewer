//! The values the shell's boundary carries.

use ehviewer_domain::destination::DrawerItem;
use ehviewer_screens::root;

use super::destination::Destination;
use super::startup::{RootDialog, SnackbarSnapshot, ToastSnapshot};

/// An entry of the navigation drawer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum DrawerDestination {
    /// The home list.
    HomePage,
    /// The subscriptions list.
    Subscription,
    /// What's hot.
    Whatshot,
    /// The toplists.
    Toplist,
    /// The favourites.
    Favourites,
    /// The history.
    History,
    /// The downloads list.
    Downloads,
    /// The settings.
    Settings,
}

impl From<DrawerItem> for DrawerDestination {
    fn from(item: DrawerItem) -> Self {
        match item {
            DrawerItem::HomePage => Self::HomePage,
            DrawerItem::Subscription => Self::Subscription,
            DrawerItem::Whatshot => Self::Whatshot,
            DrawerItem::Toplist => Self::Toplist,
            DrawerItem::Favourites => Self::Favourites,
            DrawerItem::History => Self::History,
            DrawerItem::Downloads => Self::Downloads,
            DrawerItem::Settings => Self::Settings,
        }
    }
}

impl From<DrawerDestination> for DrawerItem {
    fn from(destination: DrawerDestination) -> Self {
        match destination {
            DrawerDestination::HomePage => Self::HomePage,
            DrawerDestination::Subscription => Self::Subscription,
            DrawerDestination::Whatshot => Self::Whatshot,
            DrawerDestination::Toplist => Self::Toplist,
            DrawerDestination::Favourites => Self::Favourites,
            DrawerDestination::History => Self::History,
            DrawerDestination::Downloads => Self::Downloads,
            DrawerDestination::Settings => Self::Settings,
        }
    }
}

/// A drawer destination with its label.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DrawerEntry {
    /// The destination the entry opens.
    pub destination: DrawerDestination,
    /// The label in the snapshot's locale.
    pub label: String,
    /// The entry of the current screen.
    pub selected: bool,
}

/// The navigation drawer.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DrawerSnapshot {
    /// The entries in their order.
    pub entries: Vec<DrawerEntry>,
    /// Whether the drawer is open.
    pub open: bool,
    /// Whether a swipe opens or closes it.
    pub gestures: bool,
}

/// How far the permission to post notifications is.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum Notifications {
    /// Not asked.
    NotAsked,
    /// The platform's question is open.
    Asking,
    /// Granted, or the platform needs no permission.
    Granted,
    /// Refused, or the request failed.
    Denied,
}

impl From<root::Notifications> for Notifications {
    fn from(notifications: root::Notifications) -> Self {
        match notifications {
            root::Notifications::NotAsked => Self::NotAsked,
            root::Notifications::Asking => Self::Asking,
            root::Notifications::Granted => Self::Granted,
            root::Notifications::Denied => Self::Denied,
        }
    }
}

/// The prompt that offers a link the site does not read for editing.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct UrlPrompt {
    /// The title in the snapshot's locale.
    pub title: String,
    /// The text to edit.
    pub text: String,
}

/// The application root: what surrounds the back stack.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RootSnapshot {
    /// The navigation drawer.
    pub drawer: DrawerSnapshot,
    /// The session needs a sign-in: the stack starts on the sign-in screen.
    pub sign_in_required: bool,
    /// The notification permission.
    pub notifications: Notifications,
    /// The URL prompt, while it is open: a link the site does not read,
    /// offered for editing. `confirm_url_text` and `dismiss_dialog` answer
    /// it.
    pub url_prompt: Option<UrlPrompt>,
    /// Back closes the drawer, goes back inside a screen or pops the stack;
    /// without it the system handles Back.
    pub back_enabled: bool,
    /// The startup check's dialog on screen.
    pub dialog: Option<RootDialog>,
    /// The snackbar showing; `snackbar_finished` reports how it ended.
    pub snackbar: Option<SnackbarSnapshot>,
    /// The bottom padding floating buttons keep to clear the snackbar host,
    /// in dp; the UI reports the host's height with `snackbar_measured`.
    pub snackbar_padding: f32,
    /// The toast to show; `toast_shown` reports it.
    pub toast: Option<ToastSnapshot>,
    /// The application lock covers everything: the UI draws an opaque
    /// surface over the window and reports its focus with `lock_focused`.
    pub locked: bool,
}

/// One entry of the back stack.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct StackEntry {
    /// The entry's identity, never reused; screen handles and change notices
    /// name the entry by it.
    pub id: u64,
    /// The destination with its arguments.
    pub destination: Destination,
    /// The title of the top bar in the shell's locale; empty for a screen
    /// that names its own content.
    pub title: String,
    /// The bottom entry: the start of the stack.
    pub root: bool,
}

/// How far the application's services are.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum Phase {
    /// The services are starting.
    Starting,
    /// The services run and the navigator shows the back stack.
    Ready,
    /// The services did not start; the message carries no path, value or
    /// cookie.
    Failed {
        /// What failed.
        message: String,
    },
}

/// Everything the shell shows at one moment.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShellSnapshot {
    /// The language tag of the catalog the labels come from.
    pub locale: String,
    /// The state of the services.
    pub phase: Phase,
    /// The back stack, bottom entry first; empty until the services run.
    pub stack: Vec<StackEntry>,
    /// The application root.
    pub application: RootSnapshot,
}

/// One saved entry of the back stack.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct SavedEntry {
    /// The destination with its arguments.
    pub destination: Destination,
    /// What the screen kept, as text the platform stores unchanged.
    pub state: Option<String>,
    /// The identity of the entry, which it keeps when it is restored; a state
    /// saved without one gives the entry a new one.
    #[uniffi(default = None)]
    pub id: Option<u64>,
}

/// The back stack as the platform's saved state keeps it.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct SavedStack {
    /// The layout of the value; a stack of another version is not restored.
    pub version: u32,
    /// The entries, bottom entry first.
    pub entries: Vec<SavedEntry>,
}

/// What the platform reports when the shell starts.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct PlatformFacts {
    /// The device has an active network.
    pub has_network: bool,
    /// The platform's API level.
    pub sdk: u32,
    /// A benchmark build.
    pub benchmark: bool,
}

/// The receiver of change notifications. Both are called on an arbitrary
/// thread, after the change, without any lock held: the UI reads a new
/// snapshot.
#[uniffi::export(callback_interface)]
pub trait ShellListener: Send + Sync {
    /// The shell's snapshot changed: it is not equal to the one before. A
    /// change inside one entry alone does not call this.
    fn changed(&self);

    /// The view data of entry `entry` changed; the entry's handle answers a
    /// new snapshot.
    fn entry_changed(&self, entry: u64);
}
