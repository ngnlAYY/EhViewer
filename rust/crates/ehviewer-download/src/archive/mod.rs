//! CBZ archives of downloaded galleries: making them when a download
//! finishes, cleaning the pages up afterwards and exporting.
//!
//! An archive is `<gid>.cbz` in the download directory: the pages in order,
//! named `00000001.<ext>` and so on, then `ComicInfo.xml`. A finished download
//! with archives enabled is archived and validated; the page files and
//! [`SPIDER_INFO_FILE`] are deleted once the gallery's queen is released.

mod cbz;
mod comic;

use std::fmt;
use std::io::{self, Write};
use std::sync::Arc;

use ehviewer_archive::CbzValidationError;
use ehviewer_archive::production_zip::{OpenZip, ProductionZipError, ZipMember};
use ehviewer_archive::writer::CbzWriteError;
use ehviewer_domain::comic_info::InvalidXml;
use ehviewer_domain::comic_info_policy;
use ehviewer_domain::download_files::post_archive_pages;
use ehviewer_engine::Engine;
use ehviewer_net::gallery::GallerySite;
use ehviewer_spider::{Directory, Downloads, Gallery, ReadSeek};

pub use cbz::page_files;
use cbz::page_name;
pub(crate) use cbz::{is_extension, split_page_name};

/// The name of the comic metadata file of a download directory.
pub const COMIC_INFO_FILE: &str = ehviewer_archive::COMIC_INFO_ENTRY_NAME;
/// The name of the page metadata file of a download directory.
pub const SPIDER_INFO_FILE: &str = ehviewer_domain::spider_info::FILE_NAME;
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
    /// The archive could not be read.
    Zip(ProductionZipError),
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
            Self::Zip(error) => write!(f, "{error}"),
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

pub use ehviewer_domain::file_rules::cbz_name as archive_name;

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

/// The number of page entries the gallery's archive holds, when it has one.
///
/// # Errors
/// [`Error::Io`] for a failed lookup and [`Error::Zip`] for an archive that
/// cannot be read as a generated CBZ.
pub fn archived_pages(directory: &dyn Directory, gallery_id: i64) -> Result<Option<usize>, Error> {
    let Some((_, pages)) = archive_pages(directory, gallery_id)? else {
        return Ok(None);
    };
    Ok(Some(pages.len()))
}

/// Writes the first page of the gallery's archive as `thumb.<ext>` in
/// `directory` and returns the extension, when the archive has a first page.
///
/// # Errors
/// [`Error::Io`] and [`Error::Zip`] for an unreadable archive or a failed
/// extraction.
pub fn write_archive_cover(
    directory: &dyn Directory,
    gallery_id: i64,
) -> Result<Option<String>, Error> {
    let Some((mut zip, pages)) = archive_pages(directory, gallery_id)? else {
        return Ok(None);
    };
    let Some((index, extension, member)) = pages.first() else {
        return Ok(None);
    };
    if *index != 0 {
        return Ok(None);
    }
    extract_to(directory, &mut zip, member, &format!("thumb.{extension}"))?;
    Ok(Some(extension.clone()))
}

/// Extracts `member` as the file `name`: into a temporary file beside it that
/// is renamed when complete and deleted when the extraction fails.
fn extract_to(
    directory: &dyn Directory,
    zip: &mut Archive,
    member: &ZipMember,
    name: &str,
) -> Result<(), Error> {
    let temporary = format!("{name}.tmp");
    let written = (|| -> Result<(), Error> {
        let mut output = directory.create(&temporary)?;
        zip.extract(member, &mut output).map_err(Error::Zip)?;
        output.flush()?;
        drop(output);
        directory.rename(&temporary, name)?;
        Ok(())
    })();
    if written.is_err() {
        let _ = directory.delete(&temporary);
    }
    written
}

/// Restores the pages of the gallery's archive with indices below `limit`
/// into the download directory as page files, replacing existing files of the
/// same pages. Returns the number of restored pages; `None` without an
/// archive.
///
/// # Errors
/// [`Error::Io`] and [`Error::Zip`] for an unreadable archive or a failed
/// restore.
pub fn restore_archived_pages(
    directory: &dyn Directory,
    gallery_id: i64,
    limit: usize,
) -> Result<Option<usize>, Error> {
    let Some((mut zip, pages)) = archive_pages(directory, gallery_id)? else {
        return Ok(None);
    };
    let mut count = 0_usize;
    for (index, extension, member) in &pages {
        if *index >= limit {
            continue;
        }
        extract_to(directory, &mut zip, member, &page_name(*index, extension))?;
        count += 1;
    }
    Ok(Some(count))
}

/// Deletes the stored page files whose page index is `pages` or higher,
/// including their temporary files.
///
/// # Errors
/// Any failure to list or delete the files.
pub fn prune_pages(directory: &dyn Directory, pages: usize) -> io::Result<()> {
    for name in directory.names()? {
        if page_file_index(&name).is_some_and(|index| index >= pages) {
            directory.delete(&name)?;
        }
    }
    Ok(())
}

fn page_file_index(name: &str) -> Option<usize> {
    let name = name.strip_suffix(".tmp").unwrap_or(name);
    let (number, extension) = split_page_name(name)?;
    if extension.is_empty() {
        return None;
    }
    number.checked_sub(1)
}

pub(crate) type Archive = OpenZip<Box<dyn ReadSeek>>;

/// The pages of an archive: index from zero, extension and member.
pub(crate) type Pages = Vec<(usize, String, ZipMember)>;

pub(crate) fn archive_pages(
    directory: &dyn Directory,
    gallery_id: i64,
) -> Result<Option<(Archive, Pages)>, Error> {
    let Some(name) = find_archive(directory, gallery_id)? else {
        return Ok(None);
    };
    let zip = OpenZip::new(directory.open_seekable(&name)?).map_err(Error::Zip)?;
    let pages = page_members(zip.members())?;
    Ok(Some((zip, pages)))
}

fn page_members(members: &[ZipMember]) -> Result<Pages, Error> {
    let mut pages = Vec::new();
    for member in members {
        if !member.regular || member.encrypted {
            continue;
        }
        let Some((number, extension)) = split_page_name(&member.name) else {
            continue;
        };
        let Some(index) = number.checked_sub(1) else {
            continue;
        };
        let extension = extension.to_ascii_lowercase();
        if !is_extension(&extension) {
            continue;
        }
        pages.push((index, extension, member.clone()));
    }
    pages.sort_by_key(|(index, _, _)| *index);
    if pages
        .iter()
        .enumerate()
        .any(|(expected, (index, _, _))| *index != expected)
    {
        return Err(Error::Io(io::Error::new(
            io::ErrorKind::InvalidData,
            "archive pages are not numbered in order",
        )));
    }
    Ok(pages)
}

/// Archives the stored pages of `gallery` into `<gid>.cbz`. The archive is
/// written beside its name, validated and then renamed, so `<gid>.cbz` is
/// always complete; a failed attempt leaves no partial archive.
///
/// `gallery` is the gallery as its queen resolved it; its page count and
/// metadata are refreshed on the way.
///
/// # Errors
/// [`Error`] for a missing page, an unusable page count, a failed write or a
/// failed validation.
pub async fn archive(
    context: Context<'_>,
    directory: Arc<dyn Directory>,
    gallery: &mut Gallery,
    expected_pages: usize,
) -> Result<(), Error> {
    let (artists, made) = make(context, directory, gallery, expected_pages, ()).await;
    if let Some(artists) = artists {
        context
            .downloads
            .artists_written(gallery.summary.gallery_id, &artists);
    }
    made
}

/// [`archive`], with the artists of a new `ComicInfo.xml` returned instead of
/// reported, for a caller that reports them off the async thread. `writing` is
/// dropped once nothing writes the archive any more, which is after a dropped
/// caller has gone.
pub(crate) async fn make(
    context: Context<'_>,
    directory: Arc<dyn Directory>,
    gallery: &mut Gallery,
    expected_pages: usize,
    writing: impl Send + 'static,
) -> (Option<Vec<String>>, Result<(), Error>) {
    let name = archive_name(gallery.summary.gallery_id);
    let artists = match comic::prepare_file(context, &directory, gallery, expected_pages).await {
        Ok(artists) => artists,
        Err(error) => return (None, Err(error)),
    };
    // The task cleans up after itself, so a caller that is dropped leaves no
    // partial archive either.
    let made = tokio::task::spawn_blocking(move || {
        let temporary = format!("{name}.tmp");
        let made = write_beside(directory.as_ref(), &temporary, &name, expected_pages);
        if made.is_err()
            && let Err(error) = directory.delete(&temporary)
        {
            log::warn!("partial archive not deleted: {error}");
        }
        drop(writing);
        made
    })
    .await
    .map_err(|_| Error::Interrupted)
    .flatten();
    (artists, made)
}

/// Writes the archive as `temporary`, checks it and renames it to `name`. It is
/// on the device before it has that name: the pages are deleted after it.
fn write_beside(
    directory: &dyn Directory,
    temporary: &str,
    name: &str,
    pages: usize,
) -> Result<(), Error> {
    let output = directory.create(temporary)?;
    cbz::write(directory, output, pages)?;
    cbz::validate(directory, temporary, pages)?;
    directory.sync(temporary)?;
    directory.rename(temporary, name).map_err(Error::Io)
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

/// Deletes the page files and [`SPIDER_INFO_FILE`] of a download directory when
/// `<gid>.cbz` exists and archives are enabled. Returns whether it did.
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

/// Writes the gallery as a CBZ to `out`: a copy of `<gid>.cbz` when it
/// exists, else the stored pages archived on the way. The page count comes from
/// the gallery, else from its `ComicInfo.xml`.
///
/// The archive is read and written synchronously; call it where blocking is
/// fine.
///
/// # Errors
/// [`Error`] for an unusable page count, a missing page or a failed write.
pub async fn export_as_cbz(
    context: Context<'_>,
    directory: &Arc<dyn Directory>,
    gallery: &mut Gallery,
    out: &mut dyn Write,
) -> Result<(), Error> {
    if directory.exists(&archive_name(gallery.summary.gallery_id))? {
        let mut source = directory.open(&archive_name(gallery.summary.gallery_id))?;
        io::copy(&mut source, out)?;
        return Ok(());
    }
    let expected = comic::resolve_export_pages(directory.as_ref(), gallery)?;
    if let Some(artists) = comic::prepare_file(context, directory, gallery, expected).await? {
        context
            .downloads
            .artists_written(gallery.summary.gallery_id, &artists);
    }
    cbz::write(directory.as_ref(), out, expected)
}

#[cfg(test)]
mod tests;
