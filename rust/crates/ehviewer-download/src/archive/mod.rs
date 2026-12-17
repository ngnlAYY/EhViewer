//! CBZ archives of downloaded galleries: making them when a download
//! finishes, cleaning the pages up afterwards and exporting.
//!
//! An archive is `<gid>.cbz` in the download directory: the pages in order,
//! named `00000001.<ext>` and so on, then `ComicInfo.xml`. A finished download
//! with archives enabled is archived and validated; the page files and the
//! metadata file are deleted once the gallery's queen is released.

mod cbz;
mod comic;

use std::fmt;
use std::io::{self, Write};

use ehviewer_archive::CbzValidationError;
use ehviewer_archive::writer::CbzWriteError;
use ehviewer_domain::comic_info::InvalidXml;
use ehviewer_domain::comic_info_policy;
use ehviewer_domain::download_files::post_archive_pages;
use ehviewer_engine::Engine;
use ehviewer_net::gallery::GallerySite;
use ehviewer_spider::{Directory, Downloads, Gallery};

pub use cbz::page_files;

/// The name of the comic metadata file of a download directory.
pub const COMIC_INFO_FILE: &str = ehviewer_archive::COMIC_INFO_ENTRY_NAME;
/// The name of the page metadata file of a download directory.
pub const SPIDER_INFO_FILE: &str = ".ehviewer";
/// The most files a directory may hold when its pages are cleaned up.
const MAX_CLEANUP_FILES: usize = 100_000;

/// Why an archive could not be made.
#[derive(Debug)]
pub enum Error {
    /// A page the archive needs is not stored; the value is its index.
    PageMissing(usize),
    /// The page count is not usable.
    Pages(comic_info_policy::Error),
    /// `ComicInfo.xml` could not be encoded.
    Xml(InvalidXml),
    /// The archive could not be written.
    Write(CbzWriteError),
    /// The archive written does not match what was expected.
    Validate(CbzValidationError),
    /// A file operation failed.
    Io(io::Error),
    /// The directory holds more files than a cleanup handles.
    TooManyFiles,
    /// The task that writes the archive did not complete.
    Interrupted,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PageMissing(index) => write!(f, "page {index} is not stored"),
            Self::Pages(error) => write!(f, "{error}"),
            Self::Xml(_) => f.write_str("the comic metadata cannot be encoded"),
            Self::Write(error) => write!(f, "{error}"),
            Self::Validate(error) => write!(f, "{error}"),
            Self::Io(error) => write!(f, "{error}"),
            Self::TooManyFiles => f.write_str("the download directory holds too many files"),
            Self::Interrupted => f.write_str("the archive task did not complete"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// What the archive paths use besides the directory: the site, for the
/// metadata refresh, and where artists are reported.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    /// The engine the metadata refresh goes through.
    pub engine: &'a Engine,
    /// The gallery site the requests address.
    pub site: GallerySite,
    /// Told the artists once `ComicInfo.xml` is written.
    pub downloads: &'a dyn Downloads,
}

/// The name of the archive of a gallery.
#[must_use]
pub fn archive_name(gallery_id: i64) -> String {
    format!("{gallery_id}.cbz")
}

/// The archive of a gallery in `directory`: `<gid>.cbz`, else `<gid>.zip`.
///
/// # Errors
/// Any failure to look.
pub fn find_archive(directory: &dyn Directory, gallery_id: i64) -> io::Result<Option<String>> {
    for name in [archive_name(gallery_id), format!("{gallery_id}.zip")] {
        if directory.exists(&name)? {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

/// Archives the stored pages of `gallery` into `<gid>.cbz`. The archive is
/// written beside its name, validated and then renamed, so `<gid>.cbz` is
/// always complete; a failed attempt leaves nothing behind.
///
/// `gallery` is the gallery as its queen resolved it; its page count and
/// metadata are refreshed on the way.
///
/// # Errors
/// [`Error`] for a missing page, an unusable page count, a failed write or a
/// failed validation.
pub async fn archive(
    context: Context<'_>,
    directory: std::sync::Arc<dyn Directory>,
    gallery: &mut Gallery,
    expected_pages: usize,
) -> Result<(), Error> {
    let name = archive_name(gallery.summary.gallery_id);
    let temporary = format!("{name}.tmp");
    let made: Result<(), Error> = async {
        comic::prepare_file_async(
            context,
            std::sync::Arc::clone(&directory),
            gallery,
            expected_pages,
        )
        .await?;
        let (writing, target, finished) =
            (std::sync::Arc::clone(&directory), temporary.clone(), name);
        tokio::task::spawn_blocking(move || {
            let output = writing.create(&target)?;
            cbz::write(writing.as_ref(), output, expected_pages)?;
            cbz::validate(writing.as_ref(), &target, expected_pages)?;
            writing.rename(&target, &finished).map_err(Error::Io)
        })
        .await
        .map_err(|_| Error::Interrupted)?
    }
    .await;
    if made.is_err() {
        let dir = std::sync::Arc::clone(&directory);
        let temp = temporary;
        if let Ok(Err(error)) = tokio::task::spawn_blocking(move || dir.delete(&temp)).await {
            log::warn!("partial archive not deleted: {error}");
        }
    }
    made
}

/// Writes `ComicInfo.xml` into the download directory of `gallery`, made when
/// it is missing, and reports the artists to the library. The file is written
/// from what the gallery holds; its metadata is not refreshed.
///
/// # Errors
/// [`Error::Io`] for a directory or a file that cannot be made and
/// [`Error::Xml`] for metadata that cannot be encoded.
pub fn write_comic_info(
    downloads: &dyn Downloads,
    site: GallerySite,
    gallery: &Gallery,
) -> Result<(), Error> {
    comic::write_file(downloads, site, gallery)
}

/// Deletes the page files and the metadata file of a download directory when
/// the archive exists and archives are enabled. Returns whether the directory
/// was archived.
///
/// # Errors
/// [`Error::TooManyFiles`] and any failure to list or delete.
pub fn post_archive(
    directory: &dyn Directory,
    gallery_id: i64,
    save_as_cbz: bool,
) -> Result<bool, Error> {
    if !save_as_cbz || !directory.exists(&archive_name(gallery_id))? {
        return Ok(false);
    }
    let names = directory.names()?;
    if names.len() > MAX_CLEANUP_FILES {
        return Err(Error::TooManyFiles);
    }
    let matches: Vec<bool> = names.iter().map(|name| cbz::is_page_file(name)).collect();
    for index in post_archive_pages(&matches) {
        directory.delete(&names[index])?;
    }
    directory.delete(SPIDER_INFO_FILE)?;
    Ok(true)
}

/// Writes the gallery as a CBZ to `out`: a copy of its archive when it has
/// one, else the stored pages archived on the way. The page count comes from
/// the gallery, else from its `ComicInfo.xml`.
///
/// The pages are read and written synchronously; call it where blocking is
/// fine.
///
/// # Errors
/// [`Error`] for an unusable page count, a missing page or a failed write.
pub async fn export_as_cbz(
    context: Context<'_>,
    directory: &dyn Directory,
    gallery: &mut Gallery,
    out: &mut dyn Write,
) -> Result<(), Error> {
    if directory.exists(&archive_name(gallery.summary.gallery_id))? {
        let mut source = directory.open(&archive_name(gallery.summary.gallery_id))?;
        io::copy(&mut source, out)?;
        return Ok(());
    }
    let expected = comic::resolve_export_pages(directory, gallery)?;
    comic::prepare_file(context, directory, gallery, expected).await?;
    cbz::write(directory, out, expected)
}

#[cfg(test)]
mod tests;
