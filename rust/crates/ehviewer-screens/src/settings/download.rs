//! The download settings page: the location and the download options.

use std::sync::Arc;

use ehviewer_domain::screen::download::{Action, Effect, plan};
use ehviewer_domain::settings::catalog;
use ehviewer_effects::event::Event;
use ehviewer_effects::port::Error;
use ehviewer_effects::request::{Permission, Request, Uri};

use super::rows::{Id, Kind, Row, Summary};
use super::store;
use crate::env::{Configuration, Failure};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::view::Changes;

const TREE: Tag = 0;
const PERMISSION: Tag = 1;

/// A dialog the page shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Dialog {
    /// The default directory holds files: pick a new location, or go back to
    /// the default directory when `reset`.
    NotEmpty {
        /// Whether the other button resets the location.
        reset: bool,
    },
}

/// A message shown once.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Notice {
    /// The download location is unavailable.
    CannotGetLocation,
    /// A setting could not be stored.
    Failed(Failure),
}

/// What the page shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The rows, top to bottom.
    pub rows: Vec<Row>,
    /// The dialog.
    pub dialog: Option<Dialog>,
    /// The message to show.
    pub notice: Option<Notice>,
}

enum Message {
    TreeUsed(Result<(), Failure>),
    AppDirectoryUsed(Result<(), Failure>),
}

/// The model of the download settings page.
pub struct DownloadModel {
    config: Arc<dyn Configuration>,
    scope: Scope<Message>,
    slot: Slot,
    changes: Changes,
    commands: Vec<Command>,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
    at_default: bool,
    tree: Option<Uri>,
}

impl DownloadModel {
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
            at_default: false,
            tree: None,
        }
    }

    /// What the page shows.
    #[must_use]
    pub fn view(&self) -> View {
        let config = &*self.config;
        let counted =
            |id, setting| store::row(config, id).with(Summary::Number(config.number(setting)));
        let fixed = |id| store::row(config, id).with(Summary::Fixed);
        let media_scan = config.flag(catalog::MEDIA_SCAN);
        View {
            rows: vec![
                Row::new(Id::DownloadLocation, Kind::Action)
                    .with(Summary::Text(config.shown_location())),
                store::row(config, Id::MediaScan).with(Summary::State(media_scan)),
                counted(Id::MultiThreadDownload, catalog::MULTI_THREAD_DOWNLOAD),
                counted(Id::DownloadDelay, catalog::DOWNLOAD_DELAY),
                store::row(config, Id::TimeoutSpeed),
                counted(Id::PreloadImage, catalog::PRELOAD_IMAGE),
                fixed(Id::DownloadOriginImage),
                store::row(config, Id::SaveAsCbz),
                fixed(Id::ArchiveMetadata),
            ],
            dialog: self.dialog,
            notice: self.notice.clone(),
        }
    }

    /// The location row was tapped.
    pub fn tap(&mut self, id: Id) {
        if id == Id::DownloadLocation {
            self.act(Action::LocationTapped);
        }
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

    /// A slider was moved to `value`.
    pub fn slide(&mut self, id: Id, value: i32) {
        let stored = store::slide(&*self.config, id, value).map(drop);
        self.stored(stored);
    }

    /// The warning's "pick a new location" button.
    pub fn choose_new_location(&mut self) {
        if self.dialog.take().is_some() {
            self.act(Action::NewLocationChosen);
        }
    }

    /// The warning's other button: it goes back to the default directory
    /// when it offered a reset.
    pub fn cancel_warning(&mut self) {
        if self.dialog.take().is_some() {
            self.act(Action::WarningCancelled {
                at_default: self.at_default,
            });
        }
    }

    /// The warning was dismissed.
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

    fn act(&mut self, action: Action) {
        for effect in plan(action) {
            self.run(effect);
        }
        self.changes.bump();
    }

    fn run(&mut self, effect: Effect) {
        match effect {
            Effect::ClearDefaultDirectory => {
                let cleared = self.config.clear_default_directory();
                self.at_default = cleared.at_default;
                self.act(Action::DefaultDirectoryCleared {
                    kept: cleared.kept,
                    at_default: cleared.at_default,
                });
            }
            Effect::WarnNotEmpty { reset } => self.dialog = Some(Dialog::NotEmpty { reset }),
            Effect::PickDirectory => self.command(Request::PickDirectory, TREE),
            Effect::RequestStoragePermission => {
                self.command(
                    Request::RequestPermission(Permission::StorageWrite),
                    PERMISSION,
                );
            }
            Effect::UseAppDirectory => {
                let work = self.config.use_app_directory();
                self.scope.spawn(
                    &self.slot,
                    async move { Message::AppDirectoryUsed(work.await) },
                );
            }
            Effect::UseTree => {
                if let Some(tree) = self.tree.take() {
                    let work = self.config.use_tree(tree);
                    self.scope
                        .spawn(&self.slot, async move { Message::TreeUsed(work.await) });
                }
            }
            Effect::ReleasePermissions => self.config.release_permissions(),
            Effect::UseDefaultDirectory => self.config.use_default_directory(),
            Effect::ShowCannotGetLocation => self.notice = Some(Notice::CannotGetLocation),
        }
    }

    fn command(&mut self, request: Request, tag: Tag) {
        self.commands.push(Command::Platform { request, tag });
    }
}

impl Model for DownloadModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            match message {
                Message::TreeUsed(result) => {
                    self.act(Action::TreeUsed {
                        succeeded: result.is_ok(),
                    });
                }
                Message::AppDirectoryUsed(result) => {
                    self.act(Action::AppDirectoryUsed {
                        succeeded: result.is_ok(),
                    });
                }
            }
        }
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, tag: Tag, answer: Answer) {
        match (tag, answer) {
            (TREE, Answer::Event(Event::Picked { uri, .. })) => {
                self.tree.clone_from(&uri);
                self.act(Action::TreePicked {
                    picked: uri.is_some(),
                });
            }
            (TREE, Answer::Failed(Error::NoHandler | Error::Unsupported)) => {
                let old_platform = self.config.old_platform();
                self.act(Action::PickerMissing { old_platform });
            }
            (PERMISSION, Answer::Event(Event::PermissionAnswered { granted, .. })) => {
                self.act(Action::PermissionAnswered { granted });
            }
            (PERMISSION, Answer::Failed(_)) => {
                self.act(Action::PermissionAnswered { granted: false });
            }
            _ => {}
        }
    }
}
