//! A page's sheet and its actions, as `ehviewer_domain::screen::page_actions`
//! plans them.

use std::collections::VecDeque;

use ehviewer_domain::screen::page_actions::{Action, Effect, plan};
use ehviewer_effects::event::Event;
use ehviewer_effects::gallery::{NewImage, picture_path, prepare_directory};
use ehviewer_effects::mime::image_type;
use ehviewer_effects::port::Effects;
use ehviewer_effects::request::{Permission, Request, Uri};
use ehviewer_reader::loader::PageLoader;

use super::{Dialog, Flag, Message, Notice, ReaderModel};
use crate::navigator::{Answer, Command, Tag};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    Share,
    Copy,
    Save,
    SaveTo,
}

/// The action being run on one page.
pub(super) struct Run {
    kind: Kind,
    page: usize,
    image: Option<Uri>,
    filename: Option<String>,
    document: Option<Uri>,
}

/// What the action waits for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Waiting {
    Share,
    Permission,
    Picker,
}

enum Flow {
    Next,
    Wait,
    Report(Action),
}

/// Writes page `index` to `target`.
fn write(effects: &dyn Effects, loader: &PageLoader, index: usize, target: &Uri) -> bool {
    match effects.open_for_write(target) {
        Ok(mut file) => loader.save(index, &mut file),
        Err(error) => {
            log::warn!("the page cannot be written: {error}");
            false
        }
    }
}

impl ReaderModel {
    /// A long tap on page `index`: opens the page's sheet when the setting
    /// allows it.
    pub fn page_pressed(&mut self, index: usize) {
        if self.settings.flag(Flag::LongTapAction)
            && self
                .reading_ref()
                .is_some_and(|open| index < open.loader.size())
        {
            self.dialog = Some(Dialog::Page { index });
            self.changes.bump();
        }
    }

    /// The sheet's share item.
    pub fn share(&mut self, index: usize) {
        self.begin_action(Kind::Share, index, Action::ShareTapped);
    }

    /// The sheet's copy item.
    pub fn copy(&mut self, index: usize) {
        self.begin_action(Kind::Copy, index, Action::CopyTapped);
    }

    /// The sheet's save item.
    pub fn save(&mut self, index: usize) {
        let scoped = self.readers.platform().scoped_storage;
        self.begin_action(Kind::Save, index, Action::SaveTapped { scoped });
    }

    /// The sheet's save-to item.
    pub fn save_to(&mut self, index: usize) {
        self.begin_action(Kind::SaveTo, index, Action::SaveToTapped);
    }

    fn begin_action(&mut self, kind: Kind, page: usize, first: Action) {
        if self
            .reading_ref()
            .is_none_or(|open| page >= open.loader.size())
        {
            return;
        }
        if matches!(self.dialog, Some(Dialog::Page { .. })) {
            self.dialog = None;
        }
        self.slots.image.invalidate();
        self.waiting = None;
        self.run = Some(Run {
            kind,
            page,
            image: None,
            filename: None,
            document: None,
        });
        self.act(first);
        self.changes.bump();
    }

    fn act(&mut self, action: Action) {
        let mut queue: VecDeque<Effect> = plan(action).into();
        while let Some(effect) = queue.pop_front() {
            match self.effect(effect) {
                Flow::Next => {}
                Flow::Wait => return,
                Flow::Report(report) => queue = plan(report).into(),
            }
        }
    }

    fn ask(&mut self, request: Request, waiting: Waiting) {
        let tag = self.tag();
        self.waiting = Some((tag, waiting));
        self.commands.push(Command::Platform { request, tag });
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one arm per effect of the page actions' plan"
    )]
    fn effect(&mut self, effect: Effect) -> Flow {
        let platform = self.readers.platform();
        let Some(loader) = self.reading_ref().map(|open| open.loader.clone()) else {
            return Flow::Wait;
        };
        let Some(run) = self.run.as_mut() else {
            return Flow::Wait;
        };
        let pictures = self.effects.pictures_directory().unwrap_or_default();
        match effect {
            Effect::ProvideImage => {
                let work = self.readers.provide_image(loader, run.page);
                self.scope.spawn(
                    &self.slots.image,
                    async move { Message::Provided(work.await) },
                );
                Flow::Wait
            }
            Effect::Share { gallery_url } => {
                let Some(image) = run.image.clone() else {
                    return Flow::Wait;
                };
                let gallery_url = self
                    .reading_ref()
                    .and_then(|open| open.gallery.as_ref())
                    .filter(|_| gallery_url)
                    .map(|gallery| self.details.url(gallery.gallery_id, &gallery.token));
                self.ask(Request::ShareImage { image, gallery_url }, Waiting::Share);
                Flow::Wait
            }
            Effect::CopyToClipboard => {
                if let Some(image) = run.image.clone() {
                    let tag = self.tag();
                    self.commands.push(Command::Platform {
                        request: Request::CopyImage(image),
                        tag,
                    });
                }
                Flow::Next
            }
            Effect::ShowCopied => self.say(Notice::Copied),
            Effect::ShowCannotSave => self.say(Notice::CannotSave),
            Effect::ShowNoActivity => self.say(Notice::NoActivity),
            Effect::ShowPermissionDenied => self.say(Notice::PermissionDenied),
            Effect::RequestStoragePermission => {
                self.ask(
                    Request::RequestPermission(Permission::StorageWrite),
                    Waiting::Permission,
                );
                Flow::Wait
            }
            Effect::NameImage => {
                run.filename = loader.image_filename(run.page);
                let named = run.filename.is_some();
                Flow::Report(if run.kind == Kind::SaveTo {
                    Action::DocumentNamed { named }
                } else {
                    Action::ImageNamed {
                        named,
                        scoped: platform.scoped_storage,
                    }
                })
            }
            Effect::PreparePicturesDirectory => Flow::Report(Action::PicturesDirectoryPrepared {
                ready: self
                    .effects
                    .pictures_directory()
                    .is_some_and(|directory| prepare_directory(&directory).is_ok()),
            }),
            Effect::InsertImage { pending } => {
                let name = run.filename.clone().unwrap_or_default();
                let image = NewImage::new(&name, pending, &pictures, self.readers.now());
                run.image = self.effects.insert_image(&image).ok();
                Flow::Report(Action::ImageInserted {
                    inserted: run.image.is_some(),
                })
            }
            Effect::WriteImage => {
                let written = run
                    .image
                    .clone()
                    .is_some_and(|image| write(self.effects.as_ref(), &loader, run.page, &image));
                Flow::Report(Action::ImageWritten {
                    written,
                    scoped: platform.scoped_storage,
                })
            }
            Effect::DeleteImage => {
                if let Some(image) = run.image.take()
                    && let Err(error) = self.effects.delete_image(&image)
                {
                    log::warn!("the unwritten image was not removed: {error}");
                }
                Flow::Next
            }
            Effect::PublishImage => {
                if let Some(image) = &run.image
                    && let Err(error) = self.effects.publish_image(image)
                {
                    log::warn!("the saved image was not published: {error}");
                }
                Flow::Next
            }
            Effect::ShowSaved => {
                let name = run.filename.clone().unwrap_or_default();
                let path = if run.kind == Kind::SaveTo {
                    run.document
                        .as_ref()
                        .map(|document| document.as_str().to_owned())
                        .unwrap_or_default()
                } else {
                    picture_path(&name, platform.scoped_storage, &pictures)
                };
                self.say(Notice::Saved { path })
            }
            Effect::PickDocument => {
                let name = run.filename.clone().unwrap_or_default();
                let mime = image_type(&name).to_owned();
                self.ask(Request::CreateDocument { name, mime }, Waiting::Picker);
                Flow::Wait
            }
            Effect::WriteDocument => {
                let written = run.document.clone().is_some_and(|document| {
                    write(self.effects.as_ref(), &loader, run.page, &document)
                });
                if written {
                    Flow::Next
                } else {
                    Flow::Report(Action::SaveToFailed)
                }
            }
        }
    }

    fn say(&mut self, notice: Notice) -> Flow {
        self.notices.push_back(notice);
        Flow::Next
    }

    /// The page was copied for a share or the clipboard.
    pub(super) fn provided(&mut self, image: Option<&Uri>) {
        let Some(run) = self.run.as_mut() else {
            return;
        };
        run.image = image.cloned();
        let provided = image.is_some();
        let kind = run.kind;
        let gallery = self
            .reading_ref()
            .is_some_and(|open| open.gallery.is_some());
        let announce = self.readers.platform().announces_copy;
        self.act(if kind == Kind::Share {
            Action::ShareImageProvided { provided, gallery }
        } else {
            Action::CopyImageProvided { provided, announce }
        });
    }

    /// A platform request of an action ended.
    pub(super) fn answer(&mut self, tag: Tag, answer: Answer) {
        let Some((expected, waiting)) = self.waiting else {
            return;
        };
        if tag != expected {
            return;
        }
        self.waiting = None;
        let action = match (waiting, answer) {
            (Waiting::Share, Answer::Failed(_) | Answer::Event(Event::Unavailable { .. })) => {
                Some(Action::ChooserMissing)
            }
            (Waiting::Share, _) => None,
            (Waiting::Permission, Answer::Event(Event::PermissionAnswered { granted, .. })) => {
                Some(Action::PermissionAnswered { granted })
            }
            (Waiting::Permission, answer) => Some(Action::PermissionAnswered {
                granted: answer == Answer::Done,
            }),
            (Waiting::Picker, Answer::Event(Event::Picked { uri, .. })) => {
                if let Some(run) = self.run.as_mut() {
                    run.document.clone_from(&uri);
                }
                Some(Action::DocumentPicked {
                    picked: uri.is_some(),
                })
            }
            (Waiting::Picker, _) => Some(Action::SaveToFailed),
        };
        if let Some(action) = action {
            self.act(action);
        }
    }
}
