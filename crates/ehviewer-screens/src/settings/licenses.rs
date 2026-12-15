//! The licenses page: the libraries the application is built from.

use ehviewer_effects::request::Request;

use crate::env::Library;
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::view::Changes;

/// The model of the licenses page.
pub struct LicensesModel {
    libraries: Vec<Library>,
    commands: Vec<Command>,
    changes: Changes,
}

impl LicensesModel {
    /// The page.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            libraries: context.env.libraries().libraries(),
            commands: Vec::new(),
            changes: context.changes.clone(),
        }
    }

    /// The libraries, sorted by name.
    #[must_use]
    pub fn libraries(&self) -> &[Library] {
        &self.libraries
    }

    /// The library at `index` was tapped: opens its web page in the browser
    /// when it has one.
    pub fn open(&mut self, index: usize) {
        if let Some(url) = self
            .libraries
            .get(index)
            .and_then(|library| library.website.clone())
        {
            self.commands.push(Command::Platform {
                request: Request::OpenUrl(url),
                tag: 0,
            });
            self.changes.bump();
        }
    }
}

impl Model for LicensesModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, _tag: Tag, _answer: Answer) {}
}
