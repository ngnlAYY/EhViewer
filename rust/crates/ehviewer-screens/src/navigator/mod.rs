//! The back stack over the shell's state.
//!
//! The [`Navigator`] owns the shell's [`State`] and one [`Model`] per entry
//! of the back stack. The shell decides what a drawer click, a back press or
//! an intent does; the navigator applies the navigation effects it returns,
//! builds a model for each destination through its [`Factory`] and drops the
//! model, and with it the work in flight, when the entry leaves the stack.
//!
//! **Start.** A fresh launch starts at the shell's start destination. A
//! restored launch rebuilds the saved entries with their identities, so what
//! the renderer saved under them is theirs again; a [`SavedStack`] of another
//! version or without entries is not restored.
//!
//! **Activities.** The navigator outlives an activity. A new one has a window
//! with nothing set on it, so [`attached`](Navigator::attached) sets the
//! window's state again.
//!
//! **Links.** [`open_url`](Navigator::open_url) opens a URL as the shell's
//! rules do: a gallery list, then a gallery detail, then a reader page.
//!
//! **Work.** [`pump`](Navigator::pump) hands the platform's answers to the
//! screens that asked, collects what every model asks for and performs it:
//! platform effects through the host's `Effects`, navigation on the stack.
//! A renderer calls it each frame or when the [`Changes`] revision moves.
//!
//! **Lock.** Where the device can authenticate, the application lock
//! ([`Lock`]) covers the stack: it follows the activity's lifecycle and the
//! window's focus beside the entries.

mod entry;
mod host;
mod inputs;
mod lock;
mod model;
pub mod query;
mod saved;

use std::any::Any;
use std::sync::Arc;

use ehviewer_domain::destination::{Screen, url_destination};
use ehviewer_effects::event::Events;
use ehviewer_net::gallery::site_links::SiteLinks;
use ehviewer_screen_rules::shell::intent::Intent;
use ehviewer_screen_rules::shell::{self, Action, Config, Setup, State};

use crate::env::Env;
use crate::root::{Root, SignInGate, drawer_screen};
use crate::router::Router;
use crate::settings::Lock;
use crate::view::Changes;
use host::Host;
use lock::LOCK;

pub use entry::{Entry, EntryId, Query, Target};
pub use model::{Answer, Command, Context, Factory, Model, Saved, Tag};
pub use saved::{SavedEntry, SavedStack};

/// The key a screen's drawer registration has in the shell.
fn handle_key(id: EntryId) -> i64 {
    i64::try_from(id.number()).unwrap_or(i64::MAX)
}

/// What the navigator shows.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// The revision of the view data; it moves on every change.
    pub revision: u64,
    /// What the shell renders.
    pub shell: shell::View,
    /// The back stack, bottom entry first.
    pub stack: Vec<EntryView>,
}

/// One entry of the back stack as the renderer sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct EntryView {
    /// The entry.
    pub id: EntryId,
    /// Its destination with the arguments.
    pub destination: Target,
}

/// The back stack, its models and the shell.
pub struct Navigator {
    env: Arc<dyn Env>,
    factory: Box<dyn Factory>,
    links: SiteLinks,
    shell: State,
    stack: Vec<Entry>,
    next_id: u64,
    router: Router,
    changes: Changes,
    root: Root,
    host: Host,
    lock: Option<Lock>,
    /// The start of the monotonic time the lock measures.
    epoch: tokio::time::Instant,
}

impl Navigator {
    /// Starts the navigation: the shell of a new activity and its stack.
    /// `restored` is the stack saved before a restart, `launch` the intent
    /// that started the activity, `events` the platform's answers.
    ///
    /// # Errors
    ///
    /// [`shell::Error::LaunchPageOutOfRange`] when the application would start
    /// on the launch page and the setting names no drawer item.
    pub fn start(
        env: Arc<dyn Env>,
        factory: Box<dyn Factory>,
        events: Events,
        config: Config,
        restored: Option<SavedStack>,
        launch: Intent,
    ) -> Result<(Self, Vec<Setup>), shell::Error> {
        let handle = env.handle();
        let restored = restored.filter(SavedStack::usable);
        let top = restored
            .as_ref()
            .and_then(|stack| stack.entries.last())
            .map(|entry| entry.destination.screen());
        let (shell, setup) = State::create(config, top, launch)?;
        let entries = restored.map_or_else(
            || {
                vec![SavedEntry {
                    id: None,
                    destination: shell.start_destination(),
                    saved: None,
                }]
            },
            |stack| stack.entries,
        );
        let changes = Changes::new();
        let configuration = env.configuration();
        let lock = config.authentication_supported.then(|| {
            let context = Context {
                id: LOCK,
                env: Arc::clone(&env),
                changes: changes.child(),
            };
            Lock::new(&context, 0)
        });
        let mut navigator = Self {
            env,
            factory,
            links: SiteLinks,
            shell,
            stack: Vec::new(),
            next_id: 0,
            router: Router::new(events),
            changes,
            root: Root::new(config.need_sign_in),
            host: Host::new(handle, configuration, config.metered_warning),
            lock,
            epoch: tokio::time::Instant::now(),
        };
        navigator.restore(entries);
        Ok((navigator, setup))
    }

    /// What the navigator shows now.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            revision: self.changes.revision(),
            shell: self.shell.view(),
            stack: self
                .stack
                .iter()
                .map(|entry| EntryView {
                    id: entry.id,
                    destination: entry.destination.clone(),
                })
                .collect(),
        }
    }

    /// The back stack entries, root first.
    #[must_use]
    pub fn stack(&self) -> &[Entry] {
        &self.stack
    }

    /// The model of entry `id` as an `M`; `None` when the entry is not on the
    /// stack or its model is another type.
    #[must_use]
    pub fn model<M: Model>(&self, id: EntryId) -> Option<&M> {
        let model: &dyn Any = &*self.stack.iter().find(|entry| entry.id == id)?.model;
        model.downcast_ref()
    }

    /// The model of entry `id` as an `M`, to send it inputs; see
    /// [`model`](Self::model). Call [`pump`](Self::pump) afterwards to
    /// perform what the input asks for.
    pub fn model_mut<M: Model>(&mut self, id: EntryId) -> Option<&mut M> {
        let model: &mut dyn Any = &mut *self.stack.iter_mut().find(|entry| entry.id == id)?.model;
        model.downcast_mut()
    }

    /// The model of entry `id`, to reach the parts screens share
    /// ([`Model::actions`], [`Model::search`], [`Model::account`]); `None` when
    /// the entry is not on the stack. Call [`pump`](Self::pump) after an input.
    pub fn entry_model_mut(&mut self, id: EntryId) -> Option<&mut dyn Model> {
        let entry = self.stack.iter_mut().find(|entry| entry.id == id)?;
        Some(&mut *entry.model)
    }

    /// A receiver that wakes when the view data changes.
    #[must_use]
    pub fn subscribe(&self) -> tokio::sync::watch::Receiver<u64> {
        self.changes.subscribe()
    }

    /// The shell's state.
    #[must_use]
    pub const fn shell(&self) -> &State {
        &self.shell
    }

    /// The saved back stack.
    #[must_use]
    pub fn save(&self) -> SavedStack {
        SavedStack::new(
            self.stack
                .iter()
                .map(|entry| SavedEntry {
                    id: Some(entry.id),
                    destination: entry.destination.clone(),
                    saved: Some(entry.model.saved()),
                })
                .collect(),
        )
    }

    /// Applies a shell action. The navigation effects it returns are applied
    /// to the stack; the other effects are the host's to run, in order.
    pub fn dispatch(&mut self, action: Action) -> Vec<shell::Effect<Query>> {
        let mut rest = Vec::new();
        for effect in self.shell.update(&self.links, action) {
            match effect {
                shell::Effect::Navigate {
                    destination,
                    single_top,
                } => self.navigate(destination, single_top),
                shell::Effect::PopBackStack => {
                    self.pop();
                }
                shell::Effect::CloseNavDrawer => {
                    self.shell
                        .update(&self.links, Action::NavDrawerSettled { open: false });
                }
                shell::Effect::CloseSideSheet => {
                    self.shell
                        .update(&self.links, Action::SideSheetSettled { open: false });
                }
                other => rest.push(other),
            }
        }
        self.changes.bump();
        rest
    }

    /// Opens `destination`; `single_top` keeps the top entry when it shows
    /// the same screen and replaces its model only when the arguments differ.
    pub fn navigate(&mut self, destination: Target, single_top: bool) {
        if single_top && self.top_screen() == Some(destination.screen()) {
            if self
                .stack
                .last()
                .is_some_and(|top| top.destination == destination)
            {
                return;
            }
            self.truncate(self.stack.len() - 1);
        }
        self.push(destination, None);
        self.arrived();
    }

    /// Leaves the top entry; `false` when it is the only one.
    pub fn pop(&mut self) -> bool {
        if self.stack.len() < 2 {
            return false;
        }
        self.truncate(self.stack.len() - 1);
        self.arrived();
        true
    }

    /// Opens a site URL; `false` for an empty or unrecognised one.
    pub fn open_url(&mut self, url: &str) -> bool {
        let Some(destination) = url_destination(&self.links, url) else {
            return false;
        };
        self.navigate(destination, false);
        true
    }

    /// Hands the platform's answers to the screens, then performs what every
    /// model asks for until none asks.
    pub fn pump(&mut self) {
        let mut moved = false;
        loop {
            for routed in self.router.drain() {
                moved |= self.answer(routed.owner, routed.tag, Answer::Event(routed.event));
            }
            let mut commands = Vec::new();
            for entry in &mut self.stack {
                commands.extend(
                    entry
                        .model
                        .pump()
                        .into_iter()
                        .map(|command| (entry.id, command)),
                );
            }
            if commands.is_empty() {
                if self.pump_lock() || self.pump_host() {
                    moved = true;
                    continue;
                }
                break;
            }
            moved = true;
            for (owner, command) in commands {
                self.apply(owner, command);
            }
        }
        moved |= self.sync_drawer();
        if moved {
            self.changes.bump();
        }
    }

    /// Registers the drawer of the screens that want it and drops the
    /// registration of the others; `true` when one changed.
    fn sync_drawer(&mut self) -> bool {
        let mut moved = false;
        let reading = self.top_screen() == Some(Screen::Reader);
        for entry in &mut self.stack {
            if !drawer_screen(entry.destination.screen()) {
                continue;
            }
            let wanted = !reading && entry.model.drawer_wanted();
            if wanted != entry.drawer {
                entry.drawer = wanted;
                let key = handle_key(entry.id);
                self.shell.update(
                    &self.links,
                    if wanted {
                        Action::DrawerHandleAdded(key)
                    } else {
                        Action::DrawerHandleRemoved(key)
                    },
                );
                moved = true;
            }
        }
        moved
    }

    fn apply(&mut self, owner: EntryId, command: Command) {
        let Some(index) = self.stack.iter().position(|entry| entry.id == owner) else {
            return;
        };
        match command {
            Command::Platform { request, tag } => {
                if let Some(answer) = self.platform(owner, request, tag) {
                    self.stack[index].model.answered(tag, answer);
                }
            }
            Command::Navigate {
                destination,
                single_top,
            } => self.navigate(destination, single_top),
            Command::Pop => {
                if index + 1 == self.stack.len() {
                    self.pop();
                }
            }
            Command::SignedIn => self.signed_in(),
            Command::CloseSideSheet => {
                self.shell
                    .update(&self.links, Action::SideSheetSettled { open: false });
            }
        }
    }

    fn top_screen(&self) -> Option<Screen> {
        self.stack.last().map(|entry| entry.destination.screen())
    }

    fn new_id(&mut self) -> EntryId {
        let id = EntryId::new(self.next_id);
        self.next_id += 1;
        id
    }

    fn push(&mut self, destination: Target, saved: Option<&Saved>) {
        let id = self.new_id();
        self.insert(id, destination, saved);
    }

    fn insert(&mut self, id: EntryId, destination: Target, saved: Option<&Saved>) {
        let changes = self.changes.child();
        let context = Context {
            id,
            env: Arc::clone(&self.env),
            changes: changes.clone(),
        };
        let model = self.factory.create(context, &destination, saved);
        let drawer = drawer_screen(destination.screen());
        if drawer {
            self.shell
                .update(&self.links, Action::DrawerHandleAdded(handle_key(id)));
        }
        self.stack.push(Entry {
            id,
            destination,
            model,
            changes,
            drawer,
        });
    }

    fn truncate(&mut self, len: usize) {
        for entry in self.stack.drain(len..) {
            self.router.forget(entry.id);
            if entry.drawer {
                self.shell.update(
                    &self.links,
                    Action::DrawerHandleRemoved(handle_key(entry.id)),
                );
            }
        }
    }

    /// The session signed in: the gate lifts, any sign-in screens leave the
    /// stack, and an empty stack becomes the start destination. A duplicate
    /// signal away from a sign-in screen does nothing.
    fn signed_in(&mut self) {
        let sign_in = |screen: Screen| matches!(screen, Screen::SignIn | Screen::WebViewSignIn);
        if self.root.gate() == SignInGate::Open
            && !self
                .stack
                .iter()
                .any(|entry| sign_in(entry.destination.screen()))
        {
            return;
        }
        if let Err(error) = self.shell.signed_in() {
            log::warn!("The start destination after a sign-in is unusable: {error:?}");
            return;
        }
        self.root.signed_in();
        while self
            .stack
            .last()
            .is_some_and(|entry| sign_in(entry.destination.screen()))
        {
            self.truncate(self.stack.len() - 1);
        }
        if self.stack.is_empty() {
            let start = self.shell.start_destination();
            self.push(start, None);
        }
        self.arrived();
    }

    /// Tells the shell which screen is on top.
    fn arrived(&mut self) {
        if let Some(top) = self.stack.last_mut() {
            top.model.on_resume();
        }
        if let Some(screen) = self.top_screen() {
            self.shell
                .update(&self.links, Action::DestinationChanged(screen));
        }
        self.changes.bump();
    }
}

#[cfg(test)]
mod tests;
