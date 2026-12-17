//! The state behind the shell object and the task that pumps the navigator.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use ehviewer_i18n::Locale;
use ehviewer_screens::navigator::Navigator;
use ehviewer_screens::scope;
use tokio::runtime::Handle;
use tokio::sync::watch;

use super::types::{Phase, ShellListener};
use crate::services::Services;

/// How long the pump waits for a source that cannot wake it: the platform's
/// answers and the events of a page.
const IDLE: Duration = Duration::from_millis(250);

/// What the listener was told last, to tell what moved.
#[derive(Default)]
struct Seen {
    revision: u64,
    entries: HashMap<u64, u64>,
}

/// What a change moved.
pub(super) struct Notices {
    changed: bool,
    entries: Vec<u64>,
}

pub(super) struct State {
    pub locales: Vec<String>,
    pub locale: Locale,
    pub phase: Phase,
    pub navigator: Option<Navigator>,
    pub services: Option<Arc<Services>>,
    seen: Seen,
}

impl State {
    /// Compares the navigator with what the listener knows, and remembers it.
    /// `force` reports a change that is not the navigator's.
    fn settle(&mut self, force: bool) -> Notices {
        let Some(navigator) = &self.navigator else {
            return Notices {
                changed: force,
                entries: Vec::new(),
            };
        };
        let revision = navigator.revision();
        let mut notices = Notices {
            changed: force || revision != self.seen.revision,
            entries: Vec::new(),
        };
        self.seen.revision = revision;
        let mut known = HashMap::new();
        for (id, entry_revision) in navigator.entry_revisions() {
            let number = id.number();
            if self
                .seen
                .entries
                .get(&number)
                .is_some_and(|seen| *seen != entry_revision)
            {
                notices.entries.push(number);
            }
            known.insert(number, entry_revision);
        }
        self.seen.entries = known;
        notices
    }
}

pub(super) struct Inner {
    state: Mutex<State>,
    listener: Box<dyn ShellListener>,
}

impl Inner {
    pub(super) fn new(locales: Vec<String>, listener: Box<dyn ShellListener>) -> Arc<Self> {
        let locale = Locale::resolve(&locales);
        Arc::new(Self {
            state: Mutex::new(State {
                locales,
                locale,
                phase: Phase::Starting,
                navigator: None,
                services: None,
                seen: Seen::default(),
            }),
            listener,
        })
    }

    pub(super) fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn notify(&self, notices: Notices) {
        if notices.changed {
            self.listener.changed();
        }
        for entry in notices.entries {
            self.listener.entry_changed(entry);
        }
    }

    /// Changes the state that is not the navigator's, then tells the listener
    /// with no lock held.
    pub(super) fn change(&self, change: impl FnOnce(&mut State)) {
        let notices = {
            let mut state = self.state();
            change(&mut state);
            state.settle(true)
        };
        self.notify(notices);
    }

    /// Runs `input` on the navigator, performs what it asked for, then tells
    /// the listener what moved. `None` while the navigator does not run.
    pub(super) fn act<R>(&self, input: impl FnOnce(&mut Navigator) -> R) -> Option<R> {
        let (result, notices) = {
            let mut state = self.state();
            // The models start their work wherever the input arrives from.
            let handle = state.services.as_ref().map(|services| services.handle());
            let _runtime = handle.as_ref().map(Handle::enter);
            let navigator = state.navigator.as_mut()?;
            let result = input(navigator);
            navigator.pump();
            (result, state.settle(false))
        };
        self.notify(notices);
        Some(result)
    }

    /// Pumps the navigator on the services' runtime whenever its revision
    /// moves, a screen's work delivers a result or the idle interval ends,
    /// until the shell is gone.
    pub(super) async fn drive(shell: Weak<Self>, mut changes: watch::Receiver<u64>) {
        loop {
            tokio::select! {
                woken = changes.changed() => {
                    if woken.is_err() {
                        return;
                    }
                }
                () = scope::delivered() => {}
                () = tokio::time::sleep(IDLE) => {}
            }
            let Some(inner) = shell.upgrade() else {
                return;
            };
            inner.act(|_| ());
        }
    }
}
