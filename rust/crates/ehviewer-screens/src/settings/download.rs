//! The download settings page: the location and the download options.

use ehviewer_domain::settings::catalog;
use ehviewer_effects::event::Event;
use ehviewer_effects::port::Error;
use ehviewer_effects::request::{Permission, Request, Uri};
use ehviewer_screen_rules::download::{Action, Effect, update};

use super::page::{PageBase, StoredRows};
use super::rows::{Id, Kind, Row, Summary};
use super::store;
use crate::base::Base;
use crate::env::Failure;
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::Slot;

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
    /// The dialog.
    pub dialog: Option<Dialog>,
    /// The message to show.
    pub notice: Option<Notice>,
}

enum Message {
    Tree(Result<(), Failure>),
    AppDirectory(Result<(), Failure>),
    /// The default directory became the location.
    Default,
}

/// The model of the download settings page.
pub struct DownloadModel {
    base: Base<Message>,
    page: PageBase<Option<Notice>>,
    slot: Slot,
    dialog: Option<Dialog>,
    at_default: bool,
    tree: Option<Uri>,
}

impl DownloadModel {
    /// The page.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            base: Base::new(context),
            page: PageBase::new(context),
            slot: Slot::default(),
            dialog: None,
            at_default: false,
            tree: None,
        }
    }

    /// What the page shows.
    #[must_use]
    pub fn view(&self) -> View {
        let config = &*self.page.config;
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
            notice: self.page.notices.clone(),
        }
    }

    /// The location row was tapped.
    pub fn tap(&mut self, id: Id) {
        if id == Id::DownloadLocation {
            self.act(Action::LocationTapped);
        }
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
        self.base.bump();
    }

    fn act(&mut self, action: Action) {
        for effect in update(action) {
            self.run(effect);
        }
        self.base.bump();
    }

    fn run(&mut self, effect: Effect) {
        match effect {
            Effect::ClearDefaultDirectory => {
                let cleared = self.page.config.clear_default_directory();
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
                let work = self.page.config.use_app_directory();
                self.base
                    .spawn(&self.slot, async move { Message::AppDirectory(work.await) });
            }
            Effect::UseTree => {
                if let Some(tree) = self.tree.take() {
                    let work = self.page.config.use_tree(tree);
                    self.base
                        .spawn(&self.slot, async move { Message::Tree(work.await) });
                }
            }
            Effect::ReleasePermissions => self.page.config.release_permissions(),
            Effect::UseDefaultDirectory => {
                let work = self.page.config.use_default_directory();
                self.base.detach(async move {
                    work.await;
                    Message::Default
                });
            }
            Effect::ShowCannotGetLocation => {
                self.page.notices = Some(Notice::CannotGetLocation);
            }
        }
    }

    fn command(&mut self, request: Request, tag: Tag) {
        self.base.command(Command::Platform { request, tag });
    }
}

impl StoredRows for DownloadModel {
    type Notices = Option<Notice>;

    fn page(&mut self) -> &mut PageBase<Option<Notice>> {
        &mut self.page
    }
}

impl Model for DownloadModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.base.message() {
            match message {
                Message::Tree(result) => {
                    self.act(Action::TreeUsed {
                        succeeded: result.is_ok(),
                    });
                }
                Message::AppDirectory(result) => {
                    self.act(Action::AppDirectoryUsed {
                        succeeded: result.is_ok(),
                    });
                }
                Message::Default => self.base.bump(),
            }
        }
        self.base.take_commands()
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
                let old_platform = self.page.config.old_platform();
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
