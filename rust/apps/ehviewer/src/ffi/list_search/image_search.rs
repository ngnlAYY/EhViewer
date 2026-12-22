//! The surface of the image search screen: the handle of its entry.

use std::sync::Arc;

use ehviewer_i18n::Str;
use ehviewer_screens::image_search::{ImageSearchModel, Notice};

use super::super::access::{Access, text};
use super::super::shell::Shell;
use super::records::ImageSearchSnapshot;

/// The handle of the image search entry of the back stack.
#[derive(uniffi::Object)]
pub struct ImageSearchScreen {
    access: Access,
}

#[uniffi::export]
impl ImageSearchScreen {
    /// The handle of the image search at entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// What the screen shows; `None` when the entry left the stack or is not
    /// the image search.
    #[must_use]
    pub fn snapshot(&self) -> Option<ImageSearchSnapshot> {
        self.access
            .snapshot_with(|model: &ImageSearchModel, catalog, _| {
                let view = model.view();
                ImageSearchSnapshot {
                    heading: text(catalog, Str::SearchImage),
                    image: view.image,
                    select_text: text(catalog, Str::SelectImage),
                    searching: view.searching,
                    notice: view.notice.map(|notice| match notice {
                        Notice::SelectImageFirst => text(catalog, Str::SelectImageFirst),
                        Notice::Unreadable(failure) => failure.text(catalog),
                    }),
                }
            })
    }

    /// The select image button.
    pub fn select_image(&self) {
        self.access.write(ImageSearchModel::select_image);
    }

    /// The search button.
    pub fn search(&self) {
        self.access.write(ImageSearchModel::search);
    }

    /// The message was shown.
    pub fn dismiss_notice(&self) {
        self.access.write(ImageSearchModel::dismiss_notice);
    }
}
