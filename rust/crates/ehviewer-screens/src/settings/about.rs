//! The about page: the build, the update options and the update steps.

use std::sync::Arc;

use ehviewer_domain::screen::about::{Action, Effect, plan};
use ehviewer_domain::screen::shell::destination::Destination;
use ehviewer_domain::settings::catalog;

use super::rows::{Id, Kind, Row, Summary};
use super::store;
use crate::env::{Configuration, Failure, Offer};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::view::Changes;

use ehviewer_effects::request::Request;

/// A dialog the page shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Dialog {
    /// A release was found: asks whether to download it.
    NewVersion(Offer),
}

/// A message shown once.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Notice {
    /// The build is the latest.
    AlreadyLatest,
    /// An update step failed, with the reason.
    UpdateFailed(Failure),
    /// A setting could not be stored.
    Failed(Failure),
}

/// What the page shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The rows, top to bottom.
    pub rows: Vec<Row>,
    /// Whether an update step runs, which the renderer shows as progress.
    pub busy: bool,
    /// The dialog.
    pub dialog: Option<Dialog>,
    /// The message to show.
    pub notice: Option<Notice>,
}

enum Message {
    Checked(Result<Option<Offer>, Failure>),
    Updated(Result<(), Failure>),
}

/// A step of the update, in the order it runs.
#[derive(Clone, Copy)]
enum Step {
    Backup,
    Download,
    Install,
}

/// The model of the about page.
pub struct AboutModel {
    config: Arc<dyn Configuration>,
    scope: Scope<Message>,
    slot: Slot,
    changes: Changes,
    commands: Vec<Command>,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
    running: bool,
}

impl AboutModel {
    /// The page.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            config: context.env.configuration(),
            scope: Scope::new(context.env.handle()),
            slot: Slot::default(),
            changes: context.changes.clone(),
            commands: Vec::new(),
            dialog: None,
            notice: None,
            running: false,
        }
    }

    /// What the page shows.
    #[must_use]
    pub fn view(&self) -> View {
        let config = &*self.config;
        let build = config.build();
        let repository = format!("https://github.com/{}", build.repository);
        View {
            rows: vec![
                Row::new(Id::Declaration, Kind::Info).with(Summary::Fixed),
                Row::new(Id::Author, Kind::Info).with(Summary::Fixed),
                Row::new(
                    Id::LatestRelease,
                    Kind::Link(Some(format!("{repository}/releases"))),
                )
                .with(Summary::Text(format!("{repository}/releases"))),
                Row::new(Id::Source, Kind::Link(Some(repository.clone())))
                    .with(Summary::Text(repository)),
                Row::new(Id::License, Kind::Action),
                Row::new(Id::Version, Kind::Info).with(Summary::Build(build)),
                store::row(config, Id::BackupBeforeUpdate),
                store::row(config, Id::CiUpdateChannel),
                store::row(config, Id::AutoUpdates),
                Row::new(Id::CheckForUpdates, Kind::Action).enabled(!self.running),
            ],
            busy: self.running,
            dialog: self.dialog.clone(),
            notice: self.notice.clone(),
        }
    }

    /// A row that runs an action was tapped. The licenses row opens the
    /// licenses page.
    pub fn tap(&mut self, id: Id) {
        if id == Id::CheckForUpdates && !self.running {
            self.act(Action::CheckTapped, None, None);
        } else if id == Id::License {
            self.commands.push(Command::Navigate {
                destination: Destination::Licenses,
                single_top: false,
            });
            self.changes.bump();
        }
    }

    /// A link row was tapped: opens `url` in the browser.
    pub fn open_link(&mut self, url: String) {
        self.commands.push(Command::Platform {
            request: Request::OpenUrl(url),
            tag: 0,
        });
    }

    /// A switch was set.
    pub fn set_switch(&mut self, id: Id, on: bool) {
        let stored = store::flip(&*self.config, id, on);
        self.stored(stored);
    }

    /// An entry of a choice was picked.
    pub fn choose(&mut self, id: Id, value: i32) {
        let stored = store::choose(&*self.config, id, value);
        self.stored(stored);
    }

    /// The new version dialog's download button: backs the database up when
    /// the setting says so, downloads the package and installs it.
    pub fn confirm_update(&mut self) {
        if let Some(Dialog::NewVersion(offer)) = self.dialog.take() {
            let backup = self.config.flag(catalog::BACKUP_BEFORE_UPDATE);
            self.act(Action::UpdateConfirmed { backup }, Some(offer), None);
        }
    }

    /// The dialog was dismissed.
    pub fn dismiss(&mut self) {
        self.dialog = None;
        self.changes.bump();
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.changes.bump();
    }

    fn stored(&mut self, result: Result<(), Failure>) {
        if let Err(failure) = result {
            self.notice = Some(Notice::Failed(failure));
        }
        self.changes.bump();
    }

    fn act(&mut self, action: Action, offer: Option<Offer>, mut failure: Option<Failure>) {
        let mut steps = Vec::new();
        for effect in plan(action) {
            match effect {
                Effect::CheckForUpdate => {
                    let work = self.config.check_update(true);
                    self.running = true;
                    self.scope
                        .spawn(&self.slot, async move { Message::Checked(work.await) });
                }
                Effect::ConfirmUpdate => {
                    self.dialog = offer.clone().map(Dialog::NewVersion);
                }
                Effect::ShowLatest => self.notice = Some(Notice::AlreadyLatest),
                Effect::ShowFailed => {
                    self.notice = failure.take().map(Notice::UpdateFailed);
                }
                Effect::BackupDatabase => steps.push(Step::Backup),
                Effect::DownloadUpdate => steps.push(Step::Download),
                Effect::InstallUpdate => steps.push(Step::Install),
            }
        }
        if let (false, Some(offer)) = (steps.is_empty(), offer) {
            self.update(offer, steps);
        }
        self.changes.bump();
    }

    fn update(&mut self, offer: Offer, steps: Vec<Step>) {
        let config = Arc::clone(&self.config);
        self.running = true;
        self.scope.spawn(&self.slot, async move {
            for step in steps {
                let done = match step {
                    Step::Backup => config.backup_database().await,
                    Step::Download => config.download_update(offer.clone()).await,
                    Step::Install => config.install_update().await,
                };
                if let Err(failure) = done {
                    return Message::Updated(Err(failure));
                }
            }
            Message::Updated(Ok(()))
        });
    }
}

impl Model for AboutModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            self.running = false;
            match message {
                Message::Checked(Ok(offer)) => {
                    let found = offer.is_some();
                    self.act(Action::CheckFinished { found }, offer, None);
                }
                Message::Checked(Err(failure)) | Message::Updated(Err(failure)) => {
                    self.act(Action::Failed, None, Some(failure));
                }
                Message::Updated(Ok(())) => {}
            }
            self.changes.bump();
        }
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, _tag: Tag, _answer: Answer) {}
}
