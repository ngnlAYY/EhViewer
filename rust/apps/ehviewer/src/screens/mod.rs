//! The host's side of the screen models: [`Services`] as their
//! [`Env`] and the navigator started over them.

mod account;
mod blocking;
mod comments;
mod config;
mod configuration;
mod detail_reads;
mod details;
mod downloads;
mod failure;
mod favorites;
mod filters;
mod histories;
mod libraries;
mod lists;
mod readers;
mod searches;
mod settings_read;
mod transfers;
mod versions;

use std::sync::Arc;

use ehviewer_effects::port::Effects;
use ehviewer_effects::sdk::Sdk;
use ehviewer_i18n::{Catalog, Locale, Str};
use ehviewer_locks::Locked;
use ehviewer_screen_rules::shell::intent::Intent;
use ehviewer_screen_rules::shell::{self, Config, Setup};
use ehviewer_screens::env::{
    Account, Comments, Configuration, Details, Downloads, Env, Favorites, Filters, Histories,
    Libraries, Lists, Readers, Searches, Transfers, Versions, WebPages,
};
use ehviewer_screens::factory::Screens;
use ehviewer_screens::navigator::{Navigator, SavedStack};
use tokio::runtime::Handle;

use crate::services::Services;

pub use config::{Facts, shell_config};

impl Services {
    /// The application's language is `locale`: the tag translations and the
    /// texts the screens' models say follow it.
    pub fn follow_locale(&self, locale: Locale) {
        *self.locale.locked() = locale;
        self.tags.follow_locale(locale);
    }
}

impl Env for Services {
    fn handle(&self) -> Handle {
        Self::handle(self)
    }

    fn effects(&self) -> Arc<dyn Effects> {
        Arc::clone(&self.effects)
    }

    fn copy_notice(&self) -> Option<String> {
        Sdk::new(self.sdk).announces_copy().then(|| {
            let catalog = Catalog::new(*self.locale.locked());
            catalog.text(Str::CopiedToClipboard).to_owned()
        })
    }

    fn account(&self) -> Arc<dyn Account> {
        Arc::new(account::Sessions {
            data: Arc::clone(&self.data),
            session: Arc::clone(&self.session),
            settings: self.settings.clone(),
        })
    }

    fn web_pages(&self) -> Option<Arc<dyn WebPages>> {
        self.web_pages.clone()
    }

    fn lists(&self) -> Arc<dyn Lists> {
        Arc::new(lists::Library {
            data: Arc::clone(&self.data),
            session: Arc::clone(&self.session),
            settings: self.settings.clone(),
            tags: Arc::clone(&self.tags),
            remembered: Arc::clone(&self.remembered),
            flags: Arc::clone(&self.search_flags),
        })
    }

    fn details(&self) -> Arc<dyn Details> {
        Arc::new(details::Pages {
            data: Arc::clone(&self.data),
            notices: self.notices.clone(),
            settings: self.settings.clone(),
            thumbnails: self.images.loader().clone(),
            registry: Arc::clone(&self.registry),
            downloads: Arc::clone(&self.downloads),
            effects: Arc::clone(&self.effects),
            session: Arc::clone(&self.session),
            visits: self.visits.clone(),
        })
    }

    fn comments(&self) -> Arc<dyn Comments> {
        Arc::new(comments::Discussion {
            data: Arc::clone(&self.data),
            notices: self.notices.clone(),
        })
    }

    fn transfers(&self) -> Arc<dyn Transfers> {
        Arc::new(transfers::Offers {
            data: Arc::clone(&self.data),
            settings: self.settings.clone(),
            library: Arc::clone(self.downloads.library()),
        })
    }

    fn readers(&self) -> Arc<dyn Readers> {
        Arc::new(readers::Viewers {
            data: Arc::clone(&self.data),
            notices: self.notices.clone(),
            visits: self.visits.clone(),
            downloads: Arc::clone(&self.downloads),
            loaders: self.loaders.clone(),
            settings: self.settings.clone(),
            effects: Arc::clone(&self.effects),
            locations: Arc::clone(&self.locations),
            clock: Arc::clone(&self.clock),
            handle: Self::handle(self),
            temp: self.layout.external_temp.clone(),
        })
    }

    fn downloads(&self) -> Arc<dyn Downloads> {
        Arc::new(downloads::Queue {
            downloads: Arc::clone(&self.downloads),
            starter: self.starter.clone(),
            settings: self.settings.clone(),
            progress: Arc::clone(&self.progress),
            sdk: self.sdk,
        })
    }

    fn favorites(&self) -> Arc<dyn Favorites> {
        Arc::new(favorites::Shelf {
            data: Arc::clone(&self.data),
            session: Arc::clone(&self.session),
            settings: self.settings.clone(),
        })
    }

    fn histories(&self) -> Arc<dyn Histories> {
        Arc::new(histories::Visits {
            data: Arc::clone(&self.data),
            settings: self.settings.clone(),
            log: self.visits.clone(),
        })
    }

    fn configuration(&self) -> Arc<dyn Configuration> {
        Arc::new(configuration::Configured {
            settings: self.settings.clone(),
            changes: self.changes(),
            data: Arc::clone(&self.data),
            session: Arc::clone(&self.session),
            jar: Arc::clone(self.engine.jar()),
            clock: Arc::clone(&self.clock),
            updater: Arc::clone(&self.updater),
            layout: self.layout.clone(),
            tags: Arc::clone(&self.tags),
            history: self.search_history.clone(),
            default_downloads: self.default_downloads.clone(),
            sdk: self.sdk,
            locations: Arc::clone(&self.locations),
            moving: Arc::clone(&self.moving),
            effects: Arc::clone(&self.effects),
            downloads: Arc::clone(&self.downloads),
            system_log: self.system_log.clone(),
            info: self.info.clone(),
            database_platform: self.database_platform.clone(),
            resumes: self.resumes.clone(),
            engine: self.engine.clone(),
            handle: Self::handle(self),
        })
    }

    fn versions(&self) -> Arc<dyn Versions> {
        Arc::new(versions::Known {
            data: Arc::clone(&self.data),
            store: self.versions.clone(),
            library: Arc::clone(self.downloads.library()),
            replacements: Arc::clone(&self.replacements),
            judgements: Arc::clone(&self.judgements),
            clock: Arc::clone(&self.clock),
            settings: self.settings.clone(),
            visits: self.visits.clone(),
            handle: Self::handle(self),
        })
    }

    fn filters(&self) -> Arc<dyn Filters> {
        Arc::new(filters::Stored {
            data: Arc::clone(&self.data),
        })
    }

    fn libraries(&self) -> Arc<dyn Libraries> {
        Arc::new(libraries::Embedded)
    }

    fn searches(&self) -> Arc<dyn Searches> {
        Arc::new(searches::Stores {
            data: Arc::clone(&self.data),
            history: self.search_history.clone(),
            tags: Arc::clone(&self.tags),
            settings: self.settings.clone(),
            effects: Arc::clone(&self.effects),
        })
    }
}

/// Why the navigator did not start.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The platform's answers were taken before; one navigator owns them.
    EventsTaken,
    /// The shell cannot start with the configuration.
    Shell(shell::Error),
    /// A setting the shell reads is unreadable or holds a value of another
    /// type; the key names it.
    Setting(&'static str),
}

/// Starts the navigator over `services`. It takes the platform's answers
/// ([`Services::take_events`]), so one navigator exists per process.
///
/// # Errors
///
/// [`Error::EventsTaken`] when the answers were taken before,
/// [`Error::Shell`] when the launch page names no drawer item.
pub fn start_navigator(
    services: &Arc<Services>,
    config: Config,
    restored: Option<SavedStack>,
    launch: Intent,
) -> Result<(Navigator, Vec<Setup>), Error> {
    let events = services.take_events().ok_or(Error::EventsTaken)?;
    Navigator::start(
        Arc::clone(services) as Arc<dyn Env>,
        Box::new(Screens),
        events,
        config,
        restored,
        launch,
    )
    .map_err(Error::Shell)
}

#[cfg(test)]
mod tests;
