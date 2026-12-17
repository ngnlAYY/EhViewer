//! The advanced settings page: the logs, the database, the cloud favorites
//! backup, the caches and the language.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::screen::advanced::{Action, Effect, State};
use ehviewer_domain::settings::{catalog, language};
use ehviewer_effects::event::Event;
use ehviewer_effects::language::AppLanguage;
use ehviewer_effects::port::{Effects, Error};
use ehviewer_effects::request::{Request, Uri};
use ehviewer_effects::settings::Screen;

use super::rows::{Id, Kind, Row, Summary};
use super::store;
use crate::env::{Backup, Configuration, Failure, FavoritesPage};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::view::Changes;

const LOG: Tag = 0;
const EXPORT: Tag = 1;
const IMPORT: Tag = 2;
const DEFAULT_APPS: Tag = 3;
const DETAILS: Tag = 4;

/// A message shown once.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Notice {
    /// The logs were written to the document.
    LogDumped(Uri),
    /// Writing the logs failed.
    LogDumpFailed,
    /// The database was exported to the document.
    Exported(Uri),
    /// The export failed.
    ExportFailed,
    /// The database was imported.
    Imported,
    /// The document could not be read.
    ImportFailed,
    /// The backup stored `received` of `total` favorites.
    BackupProgress {
        /// The galleries stored so far.
        received: i32,
        /// The favorites the first page counted.
        total: i32,
    },
    /// There was nothing to back up.
    BackupNothing,
    /// The backup worked.
    BackupSucceeded,
    /// The backup failed.
    BackupFailed,
    /// A setting could not be stored, or an effect was refused.
    Failed(Failure),
}

/// What the page shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The rows, top to bottom.
    pub rows: Vec<Row>,
    /// The message to show.
    pub notice: Option<Notice>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Step {
    Log,
    Export,
    Import,
}

enum Message {
    Ended(Step, Uri, Result<(), Failure>),
    Loaded(Result<Option<FavoritesPage>, Failure>),
}

/// A step of one backup round.
#[derive(Clone, Copy)]
enum Round {
    Store,
    Wait(Duration),
    Load(bool),
}

/// The model of the advanced settings page.
pub struct AdvancedModel {
    config: Arc<dyn Configuration>,
    effects: Arc<dyn Effects>,
    state: State,
    backup: Option<Arc<dyn Backup>>,
    scope: Scope<Message>,
    steps: Slot,
    rounds: Slot,
    changes: Changes,
    commands: Vec<Command>,
    notices: VecDeque<Notice>,
}

impl AdvancedModel {
    /// The page.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            config: context.env.configuration(),
            effects: context.env.effects(),
            state: State::new(),
            backup: None,
            scope: Scope::new(context.env.handle()),
            steps: Slot::default(),
            rounds: Slot::default(),
            changes: context.changes.clone(),
            commands: Vec::new(),
            notices: VecDeque::new(),
        }
    }

    /// What the page shows.
    #[must_use]
    pub fn view(&self) -> View {
        let config = &*self.config;
        let row = |id| store::row(config, id);
        let fixed = |id| row(id).with(Summary::Fixed);
        let action = |id| Row::new(id, Kind::Action).with(Summary::Fixed);
        let mut languages = vec![language::SYSTEM.to_owned()];
        languages.extend(
            config
                .languages()
                .iter()
                .map(|tag| language::listed_language(tag).to_owned()),
        );
        let selected = language::listed_language(self.effects.app_language().setting()).to_owned();
        let mut rows = vec![
            fixed(Id::SaveParseErrorBody),
            fixed(Id::SaveCrashLog),
            action(Id::DumpLog),
            row(Id::ReadCacheSize),
            Row::new(
                Id::AppLanguage,
                Kind::Language {
                    languages,
                    selected,
                },
            ),
            fixed(Id::HardwareBitmapThreshold),
            row(Id::PreloadThumbAggressively),
            fixed(Id::AnimateItems),
            fixed(Id::DesktopSite),
            action(Id::ExportData),
            action(Id::ImportData),
        ];
        if config.signed_in() {
            rows.push(action(Id::BackupFavorites));
        }
        rows.push(Row::new(Id::OpenByDefault, Kind::Action));
        View {
            rows,
            notice: self.notices.front().cloned(),
        }
    }

    /// A row that runs an action was tapped.
    pub fn tap(&mut self, id: Id) {
        let stamp = self.config.file_stamp();
        let (request, tag) = match id {
            Id::DumpLog => (
                Request::CreateDocument {
                    name: format!("log-{stamp}.zip"),
                    mime: "application/zip".to_owned(),
                },
                LOG,
            ),
            Id::ExportData => (
                Request::CreateDocument {
                    name: format!("{stamp}.db"),
                    mime: "application/octet-stream".to_owned(),
                },
                EXPORT,
            ),
            Id::ImportData => (
                Request::OpenDocument {
                    mime: "application/octet-stream".to_owned(),
                },
                IMPORT,
            ),
            Id::OpenByDefault => (Request::OpenSettings(Screen::OpenByDefault), DEFAULT_APPS),
            Id::BackupFavorites => return self.backup_tapped(),
            _ => return,
        };
        self.commands.push(Command::Platform { request, tag });
    }

    /// A switch was set.
    pub fn set_switch(&mut self, id: Id, on: bool) {
        let stored = if id == Id::SaveCrashLog {
            self.config.set_save_crash_log(on)
        } else {
            store::flip(&*self.config, id, on)
        };
        self.stored(stored);
    }

    /// An entry of a choice was picked.
    pub fn choose(&mut self, id: Id, value: i32) {
        let stored = store::choose(&*self.config, id, value);
        self.stored(stored);
    }

    /// A slider was moved to `value`.
    pub fn slide(&mut self, id: Id, value: i32) {
        let stored = store::slide(&*self.config, id, value).map(drop);
        self.stored(stored);
    }

    /// The language `tag` (`system` for the device's) was picked.
    pub fn choose_language(&mut self, tag: &str) {
        let requested = self
            .effects
            .perform(Request::SetAppLanguage(AppLanguage::from_setting(tag)));
        if let Err(error) = requested {
            self.notices
                .push_back(Notice::Failed(Failure::new(error.to_string())));
        }
        self.changes.bump();
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notices.pop_front();
        self.changes.bump();
    }

    fn stored(&mut self, result: Result<(), Failure>) {
        if let Err(failure) = result {
            self.notices.push_back(Notice::Failed(failure));
        }
        self.changes.bump();
    }

    fn backup_tapped(&mut self) {
        self.backup = Some(Arc::from(self.config.favorites_backup()));
        self.update(Action::BackupTapped, None);
    }

    fn update(&mut self, action: Action, document: Option<&Uri>) {
        match self.state.update(action) {
            Ok(effects) => self.run(effects, document),
            Err(error) => self
                .notices
                .push_back(Notice::Failed(Failure::new(error.to_string()))),
        }
        self.changes.bump();
    }

    fn run(&mut self, effects: Vec<Effect>, document: Option<&Uri>) {
        let mut rounds = Vec::new();
        for effect in effects {
            match effect {
                Effect::DumpLog => self.start(Step::Log, document),
                Effect::ExportDatabase => self.start(Step::Export, document),
                Effect::ImportDatabase => self.start(Step::Import, document),
                Effect::LoadFavorites => rounds.push(Round::Load(false)),
                Effect::LoadNextFavorites => rounds.push(Round::Load(true)),
                Effect::StoreFavorites => rounds.push(Round::Store),
                Effect::WaitDownloadDelay => {
                    let millis = self.config.number(catalog::DOWNLOAD_DELAY);
                    let millis = u64::try_from(millis).unwrap_or_default();
                    rounds.push(Round::Wait(Duration::from_millis(millis)));
                }
                notice => self.notices.extend(notice_of(notice, document)),
            }
        }
        if let (false, Some(backup)) = (rounds.is_empty(), self.backup.clone()) {
            self.scope.spawn(&self.rounds, async move {
                Message::Loaded(round(&*backup, rounds).await)
            });
        }
    }

    fn start(&mut self, step: Step, document: Option<&Uri>) {
        let Some(document) = document.cloned() else {
            return;
        };
        let work = match step {
            Step::Log => self.config.dump_log(document.clone()),
            Step::Export => self.config.export_database(document.clone()),
            Step::Import => self.config.import_database(document.clone()),
        };
        self.scope.spawn(&self.steps, async move {
            Message::Ended(step, document, work.await)
        });
    }

    fn picked(&mut self, step: Step, document: Option<&Uri>) {
        let picked = document.is_some();
        let action = match step {
            Step::Log => Action::LogPicked { picked },
            Step::Export => Action::ExportPicked { picked },
            Step::Import => Action::ImportPicked { picked },
        };
        self.update(action, document);
    }
}

/// Runs the steps of one backup round; the last load's page, if any.
async fn round(backup: &dyn Backup, steps: Vec<Round>) -> Result<Option<FavoritesPage>, Failure> {
    let mut page = None;
    for step in steps {
        match step {
            Round::Store => backup.store().await?,
            Round::Wait(delay) => tokio::time::sleep(delay).await,
            Round::Load(next) => page = Some(backup.load(next).await?),
        }
    }
    Ok(page)
}

/// The message an effect shows; the log dump and the export name their
/// `document`.
fn notice_of(effect: Effect, document: Option<&Uri>) -> Option<Notice> {
    Some(match effect {
        Effect::ShowLogDumped => Notice::LogDumped(document?.clone()),
        Effect::ShowLogDumpFailed => Notice::LogDumpFailed,
        Effect::ShowExported => Notice::Exported(document?.clone()),
        Effect::ShowExportFailed => Notice::ExportFailed,
        Effect::ShowImported => Notice::Imported,
        Effect::ShowImportFailed => Notice::ImportFailed,
        Effect::ShowBackupProgress { received, total } => {
            Notice::BackupProgress { received, total }
        }
        Effect::ShowBackupNothing => Notice::BackupNothing,
        Effect::ShowBackupSucceeded => Notice::BackupSucceeded,
        Effect::ShowBackupFailed => Notice::BackupFailed,
        _ => return None,
    })
}

impl Model for AdvancedModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            match message {
                Message::Ended(step, document, result) => {
                    let succeeded = result.is_ok();
                    let action = match step {
                        Step::Log => Action::LogDumped { succeeded },
                        Step::Export => Action::Exported { succeeded },
                        Step::Import => Action::Imported { succeeded },
                    };
                    self.update(action, Some(&document));
                }
                Message::Loaded(Ok(Some(page))) => self.update(Action::FavoritesLoaded(page), None),
                Message::Loaded(Ok(None)) => {}
                Message::Loaded(Err(_)) => self.update(Action::BackupFailed, None),
            }
        }
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, tag: Tag, answer: Answer) {
        let uri = match &answer {
            Answer::Event(Event::Picked { uri, .. }) => uri.clone(),
            _ => None,
        };
        match tag {
            LOG => self.picked(Step::Log, uri.as_ref()),
            EXPORT => self.picked(Step::Export, uri.as_ref()),
            IMPORT => self.picked(Step::Import, uri.as_ref()),
            DEFAULT_APPS
                if matches!(
                    answer,
                    Answer::Failed(Error::NoHandler | Error::Unsupported)
                ) =>
            {
                self.commands.push(Command::Platform {
                    request: Request::OpenSettings(Screen::ApplicationDetails),
                    tag: DETAILS,
                });
            }
            _ => {}
        }
    }
}
