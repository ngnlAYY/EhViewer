//! The settings hub: the list of settings pages.

use std::convert::Infallible;

use ehviewer_domain::destination::Destination;

use super::rows::{Id, Kind, Row};
use crate::base::Base;
use crate::navigator::{Command, Context, Model, Saved};

/// The pages the hub lists, in order.
const PAGES: [Id; 5] = [Id::Eh, Id::Download, Id::Privacy, Id::Advanced, Id::About];

/// The model of the settings hub.
pub struct SettingsModel {
    base: Base<Infallible>,
}

impl SettingsModel {
    /// The hub.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            base: Base::new(context),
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
        self.base.navigate(destination);
        self.base.bump();
    }
}

impl Model for SettingsModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        self.base.take_commands()
    }
}
