//! Saving an image to the shared pictures.

use std::io;
use std::path::{Path, PathBuf};

use crate::mime;

/// The application's directory below the shared pictures directory.
pub const DIRECTORY: &str = "EhViewer";

/// The scoped-storage location of the application's pictures, relative to the
/// shared storage.
pub const SCOPED_DIRECTORY: &str = "Pictures/EhViewer";

/// Where a new image is placed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Placement {
    /// Scoped storage: below this relative path, pending until it is written.
    Pending {
        /// The directory relative to the shared storage.
        relative_path: String,
    },
    /// Shared storage before scoped storage: at this path.
    Shared {
        /// The file's path.
        path: String,
    },
}

/// The record that adds an image to the media store.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewImage {
    /// The file name.
    pub display_name: String,
    /// The MIME type, from the name's extension.
    pub mime_type: String,
    /// When the image was added, in seconds since the epoch.
    pub date_added: i64,
    /// Where the image goes.
    pub placement: Placement,
}

impl NewImage {
    /// The record of the image `filename`: `pending` places it below
    /// [`SCOPED_DIRECTORY`] until it is published, otherwise at its path in
    /// the application's directory of `pictures`, the shared pictures
    /// directory.
    #[must_use]
    pub fn new(filename: &str, pending: bool, pictures: &Path, now: i64) -> Self {
        let placement = if pending {
            Placement::Pending {
                relative_path: SCOPED_DIRECTORY.to_owned(),
            }
        } else {
            Placement::Shared {
                path: picture_path(filename, false, pictures),
            }
        };
        Self {
            display_name: filename.to_owned(),
            mime_type: mime::image_type(filename).to_owned(),
            date_added: now,
            placement,
        }
    }
}

/// The application's directory below the shared pictures directory
/// `pictures`.
#[must_use]
pub fn app_directory(pictures: &Path) -> PathBuf {
    pictures.join(DIRECTORY)
}

/// The path text of the image `filename`: below [`SCOPED_DIRECTORY`] when
/// `scoped`, otherwise in the application's directory of `pictures`.
#[must_use]
pub fn picture_path(filename: &str, scoped: bool, pictures: &Path) -> String {
    let directory = if scoped {
        SCOPED_DIRECTORY.to_owned()
    } else {
        app_directory(pictures).display().to_string()
    };
    format!("{directory}/{filename}")
}

/// Makes sure the application's directory of `pictures` exists and returns it.
///
/// # Errors
/// The failure to create it, such as a file in its place.
pub fn prepare_directory(pictures: &Path) -> io::Result<PathBuf> {
    let directory = app_directory(pictures);
    std::fs::create_dir_all(&directory)?;
    Ok(directory)
}

#[cfg(test)]
mod tests;
