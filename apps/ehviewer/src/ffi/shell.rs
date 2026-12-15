//! The application shell: services, drawer and selection.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use ehviewer_domain::screen::shell::destination::DrawerItem;
use ehviewer_i18n::{Catalog, Locale, Str};

use super::launch;
use super::types::{DrawerDestination, DrawerEntry, Phase, ShellListener, ShellSnapshot};

/// The label key of a drawer item.
const fn label(item: DrawerItem) -> Str {
    match item {
        DrawerItem::HomePage => Str::Homepage,
        DrawerItem::Subscription => Str::Subscription,
        DrawerItem::Whatshot => Str::WhatsHot,
        DrawerItem::Toplist => Str::Toplist,
        DrawerItem::Favourites => Str::Favourite,
        DrawerItem::History => Str::History,
        DrawerItem::Downloads => Str::Downloads,
        DrawerItem::Settings => Str::Settings,
    }
}

struct State {
    locales: Vec<String>,
    phase: Phase,
    selected: DrawerItem,
}

struct Inner {
    state: Mutex<State>,
    listener: Box<dyn ShellListener>,
}

impl Inner {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Applies `change` to the state, then tells the listener with no lock
    /// held.
    fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state());
        self.listener.changed();
    }
}

/// The application shell the UI binds: it starts the services, answers the
/// snapshot and takes the inputs.
#[derive(uniffi::Object)]
pub struct Shell {
    inner: Arc<Inner>,
}

impl Shell {
    /// A shell whose services start in `launch`, which runs on its own
    /// thread.
    pub(super) fn with_launcher(
        locales: Vec<String>,
        listener: Box<dyn ShellListener>,
        launch: impl FnOnce() -> Result<(), String> + Send + 'static,
    ) -> Arc<Self> {
        let inner = Arc::new(Inner {
            state: Mutex::new(State {
                locales,
                phase: Phase::Starting,
                selected: DrawerItem::HomePage,
            }),
            listener,
        });
        let started = Arc::clone(&inner);
        // The thread ends with the start; the shell does not wait for it.
        thread::spawn(move || {
            let outcome = launch();
            started.update(|state| match outcome {
                Ok(()) => state.phase = Phase::Ready,
                Err(message) => state.phase = Phase::Failed { message },
            });
        });
        Arc::new(Self { inner })
    }
}

#[uniffi::export]
impl Shell {
    /// Starts the application's services on a thread of their own and returns
    /// at once. `locales` are the device's language tags, most preferred
    /// first; `listener` is told after every change, the end of the start
    /// included.
    #[uniffi::constructor]
    #[must_use]
    pub fn start(locales: Vec<String>, listener: Box<dyn ShellListener>) -> Arc<Self> {
        Self::with_launcher(locales, listener, launch::services)
    }

    /// The shell as it is now.
    #[must_use]
    pub fn snapshot(&self) -> ShellSnapshot {
        let state = self.inner.state();
        let locale = Locale::resolve(&state.locales);
        let catalog = Catalog::new(locale);
        ShellSnapshot {
            locale: locale.tag().to_owned(),
            phase: state.phase.clone(),
            drawer: DrawerItem::ALL
                .into_iter()
                .map(|item| DrawerEntry {
                    destination: item.into(),
                    label: catalog.text(label(item)).to_owned(),
                })
                .collect(),
            selected: state.selected.into(),
        }
    }

    /// Selects a drawer entry.
    pub fn select(&self, destination: DrawerDestination) {
        self.inner
            .update(|state| state.selected = destination.into());
    }

    /// Replaces the device's language tags, most preferred first.
    pub fn set_locales(&self, locales: Vec<String>) {
        self.inner.update(|state| state.locales = locales);
    }
}
