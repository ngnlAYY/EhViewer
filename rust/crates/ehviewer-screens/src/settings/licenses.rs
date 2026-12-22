//! The licenses page: the libraries the application is built from.

use std::convert::Infallible;

use ehviewer_effects::request::Request;

use crate::base::{Base, no_browser};
use crate::env::{Failure, Library};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};

/// The model of the licenses page.
pub struct LicensesModel {
    base: Base<Infallible>,
    libraries: Vec<Library>,
    notice: Option<Failure>,
}

impl LicensesModel {
    /// The page.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            base: Base::new(context),
            libraries: context.env.libraries().libraries(),
            notice: None,
        }
    }

    /// The libraries, sorted by name.
    #[must_use]
    pub fn libraries(&self) -> &[Library] {
        &self.libraries
    }

    /// The message to show: a link that no application takes.
    #[must_use]
    pub const fn notice(&self) -> Option<&Failure> {
        self.notice.as_ref()
    }

    /// The library at `index` was tapped: opens its web page in the browser
    /// when it has one.
    pub fn open(&mut self, index: usize) {
        if let Some(url) = self
            .libraries
            .get(index)
            .and_then(|library| library.website.clone())
        {
            self.base.ask(Request::OpenUrl(url));
            self.base.bump();
        }
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.base.bump();
    }
}

impl Model for LicensesModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        self.base.take_commands()
    }

    fn answered(&mut self, _tag: Tag, answer: Answer) {
        if let Some(failure) = no_browser(&answer) {
            self.notice = Some(failure);
            self.base.bump();
        }
    }
}
