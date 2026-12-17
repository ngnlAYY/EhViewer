//! The settings hub: the list of settings pages.

use ehviewer_domain::screen::shell::destination::Destination;

use super::rows::{Id, Kind, Row};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::view::Changes;

/// The pages the hub lists, in order.
const PAGES: [Id; 5] = [Id::Eh, Id::Download, Id::Privacy, Id::Advanced, Id::About];

/// The model of the settings hub.
pub struct SettingsModel {
    changes: Changes,
    commands: Vec<Command>,
}

impl SettingsModel {
    /// The hub.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            changes: context.changes.clone(),
            commands: Vec::new(),
        }
    }

    /// The rows, each leading to a settings page.
    #[must_use]
    pub fn rows(&self) -> Vec<Row> {
        PAGES.map(|id| Row::new(id, Kind::Page)).to_vec()
    }

    /// The row `id` was tapped: opens its page.
    pub fn open(&mut self, id: Id) {
        let destination = match id {
            Id::Eh => Destination::EhSettings,
            Id::Download => Destination::DownloadSettings,
            Id::Privacy => Destination::PrivacySettings,
            Id::Advanced => Destination::AdvancedSettings,
            Id::About => Destination::AboutSettings,
            _ => return,
        };
        self.commands.push(Command::Navigate {
            destination,
            single_top: false,
        });
        self.changes.bump();
    }
}

impl Model for SettingsModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, _tag: Tag, _answer: Answer) {}
}
