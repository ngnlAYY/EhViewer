//! What every screen model holds: its work, its revision and what it asks of
//! the navigator.

use std::future::Future;

use ehviewer_effects::port;
use ehviewer_effects::request::Request;
use ehviewer_i18n::Str;

use crate::env::Failure;
use crate::navigator::{Answer, Command, Context, Tag, Target};
use crate::scope::{Scope, Slot};
use crate::view::Changes;

/// The part of a screen model that runs its work and collects its commands.
///
/// A model's [`pump`](crate::navigator::Model::pump) takes each message with
/// [`message`](Self::message), delivers it, [`bump`](Self::bump)s, and returns
/// [`take_commands`](Self::take_commands).
pub struct Base<M> {
    scope: Scope<M>,
    changes: Changes,
    commands: Vec<Command>,
    next_tag: Tag,
}

impl<M: Send + 'static> Base<M> {
    /// The base of the model `context` describes: its work runs on the host's
    /// runtime.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            scope: Scope::new(context.env.handle()),
            changes: context.changes.clone(),
            commands: Vec::new(),
            next_tag: 0,
        }
    }

    /// Records that the view data changed.
    pub fn bump(&self) {
        self.changes.bump();
    }

    /// The counter of the view data.
    #[cfg(test)]
    pub(crate) const fn changes(&self) -> &Changes {
        &self.changes
    }

    /// A number no earlier call returned.
    #[must_use]
    pub const fn tag(&mut self) -> Tag {
        let tag = self.next_tag;
        self.next_tag += 1;
        tag
    }

    /// Asks the navigator for `command`.
    pub fn command(&mut self, command: Command) {
        self.commands.push(command);
    }

    /// Asks the navigator to open `destination` above this screen.
    pub fn navigate(&mut self, destination: Target) {
        self.command(Command::Navigate {
            destination,
            single_top: false,
        });
    }

    /// Asks the platform for `request`; the answer comes with the returned
    /// tag.
    pub fn ask(&mut self, request: Request) -> Tag {
        let tag = self.tag();
        self.command(Command::Platform { request, tag });
        tag
    }

    /// Starts `work` as the latest request of `slot`, see [`Scope::spawn`].
    pub fn spawn(&mut self, slot: &Slot, work: impl Future<Output = M> + Send + 'static) {
        let _ = self.scope.spawn(slot, work);
    }

    /// Starts `work` that nothing supersedes.
    pub fn detach(&mut self, work: impl Future<Output = M> + Send + 'static) {
        self.spawn(&Slot::default(), work);
    }

    /// Starts `work` that leaving the screen does not abort, see
    /// [`Scope::commit`].
    pub fn commit(&mut self, work: impl Future<Output = M> + Send + 'static) {
        self.scope.commit(work);
    }

    /// The next message that is already there, see [`Scope::try_next`].
    pub fn message(&mut self) -> Option<M> {
        self.scope.try_next()
    }

    /// Aborts the work and takes the messages not yet read, see
    /// [`Scope::finish`].
    pub fn finish(&mut self) -> Vec<M> {
        self.scope.finish()
    }

    /// What the model asked for since the last call.
    pub fn take_commands(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.commands)
    }
}

/// What to tell the user when `answer`, the end of a request that opens a
/// link, says that no application takes it.
#[must_use]
pub(crate) fn no_browser(answer: &Answer) -> Option<Failure> {
    matches!(answer, Answer::Failed(port::Error::NoHandler))
        .then(|| Failure::keyed(Str::NoBrowserInstalled))
}

#[cfg(test)]
mod tests;
