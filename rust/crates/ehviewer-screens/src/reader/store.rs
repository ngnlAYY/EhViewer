//! The file work of a page's save. It copies a whole page, so it runs on a
//! blocking thread, from the first step that touches a file to the last: a
//! reader that closes meanwhile leaves no image half way.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

use ehviewer_effects::gallery::{NewImage, picture_path};
use ehviewer_effects::port::Effects;
use ehviewer_effects::request::Uri;
use ehviewer_reader::loader::PageLoader;
use ehviewer_screen_rules::page_actions::{Action, Effect, update};

use super::Notice;
use crate::env::Readers;

pub(super) struct Save {
    pub effects: Arc<dyn Effects>,
    pub readers: Arc<dyn Readers>,
    pub loader: PageLoader,
    pub page: usize,
    /// Whether the platform is Android 10 or later.
    pub scoped: bool,
    /// The file name of the page.
    pub name: String,
    pub pictures: PathBuf,
    /// The document the user picked; `None` saves to the pictures directory.
    pub document: Option<Uri>,
}

impl Save {
    /// Runs `steps` and the steps their reports lead to, and returns what to
    /// tell the user, in order.
    pub(super) fn run(self, mut steps: VecDeque<Effect>) -> Vec<Notice> {
        let mut notices = Vec::new();
        let mut image = None;
        while let Some(step) = steps.pop_front() {
            let report = match step {
                Effect::InsertImage { pending } => {
                    let new =
                        NewImage::new(&self.name, pending, &self.pictures, self.readers.now());
                    image = self.effects.insert_image(&new).ok();
                    Some(Action::ImageInserted {
                        inserted: image.is_some(),
                    })
                }
                Effect::WriteImage => Some(Action::ImageWritten {
                    written: image.as_ref().is_some_and(|image| self.write(image)),
                    scoped: self.scoped,
                }),
                Effect::WriteDocument => {
                    let written = self
                        .document
                        .as_ref()
                        .is_some_and(|document| self.write(document));
                    (!written).then_some(Action::SaveToFailed)
                }
                Effect::DeleteImage => {
                    if let Some(image) = image.take()
                        && let Err(error) = self.effects.delete_image(&image)
                    {
                        log::warn!("the unwritten image was not removed: {error}");
                    }
                    None
                }
                Effect::PublishImage => {
                    if let Some(image) = &image
                        && let Err(error) = self.effects.publish_image(image)
                    {
                        log::warn!("the saved image was not published: {error}");
                    }
                    None
                }
                Effect::ShowSaved => {
                    let path = self.document.as_ref().map_or_else(
                        || picture_path(&self.name, self.scoped, &self.pictures),
                        |document| self.readers.shown_document(document),
                    );
                    notices.push(Notice::Saved { path });
                    None
                }
                Effect::ShowCannotSave => {
                    notices.push(Notice::CannotSave);
                    None
                }
                Effect::ShowNoActivity => {
                    notices.push(Notice::NoActivity);
                    None
                }
                // The other steps come before the first that touches a file.
                _ => None,
            };
            if let Some(report) = report {
                steps = update(report).into();
            }
        }
        notices
    }

    fn write(&self, target: &Uri) -> bool {
        match self.effects.open_for_write(target) {
            Ok(mut file) => {
                self.loader.save(self.page, &mut file)
                    && file
                        .finish()
                        .map_err(|error| log::warn!("the page is not stored: {error}"))
                        .is_ok()
            }
            Err(error) => {
                log::warn!("the page cannot be written: {error}");
                false
            }
        }
    }
}
