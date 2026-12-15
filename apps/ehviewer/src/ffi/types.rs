//! The values the shell's boundary carries.

use ehviewer_domain::screen::shell::destination::DrawerItem;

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
}

/// How far the application's services are.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum Phase {
    /// The services are starting.
    Starting,
    /// The services run.
    Ready,
    /// The services did not start; the message carries no path, value or
    /// cookie.
    Failed {
        /// What failed.
        message: String,
    },
}

/// Everything the shell shows at one moment.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ShellSnapshot {
    /// The language tag of the catalog the labels come from.
    pub locale: String,
    /// The state of the services.
    pub phase: Phase,
    /// The drawer's entries in their order.
    pub drawer: Vec<DrawerEntry>,
    /// The selected entry.
    pub selected: DrawerDestination,
}

/// The receiver of change notifications. It is called on an arbitrary thread,
/// after the change, without any lock held: the UI reads a new snapshot.
#[uniffi::export(callback_interface)]
pub trait ShellListener: Send + Sync {
    /// The shell's snapshot changed.
    fn changed(&self);
}
