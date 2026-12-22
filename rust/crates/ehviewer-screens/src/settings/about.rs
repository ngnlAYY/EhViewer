//! The about page: the build, the update options and the update steps.

use std::sync::Arc;

use ehviewer_domain::destination::Destination;
use ehviewer_domain::settings::catalog;
use ehviewer_screen_rules::about::{Action, Effect, update};

use ehviewer_effects::request::Request;

use super::page::{PageBase, StoredRows};
use super::rows::{Id, Kind, Row, Summary};
use super::store;
use crate::base::Base;
use crate::env::{Failure, Offer};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::Slot;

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

impl From<Failure> for Notice {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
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
    base: Base<Message>,
    page: PageBase<Option<Notice>>,
    slot: Slot,
    dialog: Option<Dialog>,
    running: bool,
}

impl AboutModel {
    /// The page.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            base: Base::new(context),
            page: PageBase::new(context),
            slot: Slot::default(),
            dialog: None,
            running: false,
        }
    }

    /// What the page shows.
    #[must_use]
    pub fn view(&self) -> View {
        let config = &*self.page.config;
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
            notice: self.page.notices.clone(),
        }
    }

    /// A row that runs an action was tapped. The licenses row opens the
    /// licenses page.
    pub fn tap(&mut self, id: Id) {
        if id == Id::CheckForUpdates && !self.running {
            self.act(Action::CheckTapped, None, None);
        } else if id == Id::License {
            self.base.navigate(Destination::Licenses);
            self.base.bump();
        }
    }

    /// A link row was tapped: opens `url` in the browser.
    pub fn open_link(&mut self, url: String) {
        self.base.ask(Request::OpenUrl(url));
    }

    /// The new version dialog's download button: backs the database up when
    /// the setting says so, downloads the package and installs it.
    pub fn confirm_update(&mut self) {
        if let Some(Dialog::NewVersion(offer)) = self.dialog.take() {
            let backup = self.page.config.flag(catalog::BACKUP_BEFORE_UPDATE);
            self.act(Action::UpdateConfirmed { backup }, Some(offer), None);
        }
    }

    /// The dialog was dismissed.
    pub fn dismiss(&mut self) {
        self.dialog = None;
        self.base.bump();
    }

    fn act(&mut self, action: Action, offer: Option<Offer>, mut failure: Option<Failure>) {
        let mut steps = Vec::new();
        for effect in update(action) {
            match effect {
                Effect::CheckForUpdate => {
                    let work = self.page.config.check_update(true);
                    self.running = true;
                    self.base
                        .spawn(&self.slot, async move { Message::Checked(work.await) });
                }
                Effect::ConfirmUpdate => {
                    self.dialog = offer.clone().map(Dialog::NewVersion);
                }
                Effect::ShowLatest => self.page.notices = Some(Notice::AlreadyLatest),
                Effect::ShowFailed => {
                    self.page.notices = failure.take().map(Notice::UpdateFailed);
                }
                Effect::BackupDatabase => steps.push(Step::Backup),
                Effect::DownloadUpdate => steps.push(Step::Download),
                Effect::InstallUpdate => steps.push(Step::Install),
            }
        }
        if let (false, Some(offer)) = (steps.is_empty(), offer) {
            self.update(offer, steps);
        }
        self.base.bump();
    }

    fn update(&mut self, offer: Offer, steps: Vec<Step>) {
        let config = Arc::clone(&self.page.config);
        self.running = true;
        self.base.spawn(&self.slot, async move {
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

impl StoredRows for AboutModel {
    type Notices = Option<Notice>;

    fn page(&mut self) -> &mut PageBase<Option<Notice>> {
        &mut self.page
    }
}

impl Model for AboutModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.base.message() {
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
            self.base.bump();
        }
        self.base.take_commands()
    }

    fn answered(&mut self, _tag: Tag, answer: Answer) {
        self.page.link_answered(&answer);
    }
}
