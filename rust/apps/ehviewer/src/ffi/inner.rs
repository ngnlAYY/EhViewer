//! The state behind the shell object and the task that pumps the navigator.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use ehviewer_i18n::Locale;
use ehviewer_locks::Locked;
use ehviewer_screens::navigator::{Entry, EntryId, Navigator};
use ehviewer_screens::{root, scope};
use tokio::runtime::Handle;
use tokio::sync::watch;

use super::types::{Phase, ShellListener};
use crate::services::Services;

/// Everything the shell's snapshot is made of: while it is equal, so is the
/// snapshot.
#[derive(PartialEq)]
struct Shown {
    phase: Phase,
    locale: Locale,
    /// The back stack; an entry's destination, and so its title, is fixed.
    stack: Vec<EntryId>,
    root: Option<root::View>,
    locked: bool,
}

/// What the listener was told last, to tell what moved.
#[derive(Default)]
struct Seen {
    revision: Option<u64>,
    shown: Option<Shown>,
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
    /// How often the locale changed, which the revisions of rows carry.
    pub locale_changes: u64,
    pub phase: Phase,
    pub navigator: Option<Navigator>,
    pub services: Option<Arc<Services>>,
    seen: Seen,
}

impl State {
    fn shown(&self) -> Shown {
        let navigator = self.navigator.as_ref();
        Shown {
            phase: self.phase.clone(),
            locale: self.locale,
            stack: navigator.map_or_else(Vec::new, |navigator| {
                navigator.stack().iter().map(Entry::id).collect()
            }),
            root: navigator.map(Navigator::root_view),
            locked: navigator.is_some_and(Navigator::locked),
        }
    }

    /// Compares the state with what the listener knows, and remembers it.
    /// `outside` says that something beside the navigator may have changed;
    /// without it, nothing is allocated while the navigator's revision stands.
    fn settle(&mut self, outside: bool) -> Notices {
        let mut notices = Notices {
            changed: false,
            entries: Vec::new(),
        };
        let revision = self.navigator.as_ref().map(Navigator::revision);
        let moved = revision != self.seen.revision;
        if moved && let Some(navigator) = &self.navigator {
            let revisions = navigator.entry_revisions();
            for &(id, current) in &revisions {
                let number = id.number();
                if self
                    .seen
                    .entries
                    .insert(number, current)
                    .is_some_and(|seen| seen != current)
                {
                    notices.entries.push(number);
                }
            }
            // An entry that left the stack is forgotten.
            if self.seen.entries.len() > revisions.len() {
                self.seen
                    .entries
                    .retain(|number, _| revisions.iter().any(|(id, _)| id.number() == *number));
            }
        }
        self.seen.revision = revision;
        if outside || moved {
            let shown = Some(self.shown());
            notices.changed = shown != self.seen.shown;
            self.seen.shown = shown;
        }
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
                locale_changes: 0,
                phase: Phase::Starting,
                navigator: None,
                services: None,
                seen: Seen::default(),
            }),
            listener,
        })
    }

    pub(super) fn state(&self) -> MutexGuard<'_, State> {
        self.state.locked()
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
    /// moves or something for the screens arrives (`scope::wake`), until the
    /// shell is gone. A revision that an input's own pump already settled
    /// does not pump again.
    pub(super) async fn drive(shell: Weak<Self>, mut changes: watch::Receiver<u64>) {
        let mut wakes = scope::wakes();
        // What arrived before this subscription waits too.
        wakes.mark_changed();
        loop {
            let moved = tokio::select! {
                woken = changes.changed() => {
                    if woken.is_err() {
                        return;
                    }
                    Some(*changes.borrow_and_update())
                }
                _ = wakes.changed() => None,
            };
            let Some(inner) = shell.upgrade() else {
                return;
            };
            if moved.is_some() && moved == inner.state().seen.revision {
                continue;
            }
            inner.act(|_| ());
        }
    }

    /// Has the screens read again with each dictionary of tag translations
    /// that `loads` announces, until the shell or the dictionary is gone.
    pub(super) async fn follow_translations(shell: Weak<Self>, mut loads: watch::Receiver<()>) {
        while loads.changed().await.is_ok() {
            let Some(inner) = shell.upgrade() else {
                return;
            };
            inner.act(Navigator::translations_changed);
        }
    }
}
