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
use ehviewer_archive::production_zip::{self, ProductionZipError, ZipMember, ZipScan};
use ehviewer_archive::writer::CbzWriteError;
use ehviewer_domain::comic_info::InvalidXml;
use ehviewer_domain::comic_info_policy;
use ehviewer_domain::download_files::{page_filename, post_archive_pages};
use ehviewer_engine::Engine;
use ehviewer_net::gallery::GallerySite;
use ehviewer_spider::{Directory, Downloads, Gallery, ReadSeek};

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
    let Some((mut source, pages)) = archive_pages(directory, gallery_id)? else {
        return Ok(None);
    };
    let Some((index, extension, member)) = pages.first() else {
        return Ok(None);
    };
    if *index != 0 {
        return Ok(None);
    }
    let name = format!("thumb.{extension}");
    let temporary = format!("{name}.tmp");
    let written = (|| -> Result<(), Error> {
        let mut output = directory.create(&temporary)?;
        production_zip::extract(&mut source, None, member, &mut output).map_err(Error::Zip)?;
        output.flush()?;
        drop(output);
        directory.rename(&temporary, &name)?;
        Ok(())
    })();
    if let Err(error) = written {
        let _ = directory.delete(&temporary);
        return Err(error);
    }
    Ok(Some(extension.clone()))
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
    let Some((mut source, pages)) = archive_pages(directory, gallery_id)? else {
        return Ok(None);
    };
    let mut count = 0_usize;
    for (index, extension, member) in &pages {
        if *index >= limit {
            continue;
        }
        let name = page_name(*index, extension);
        let temporary = format!("{name}.tmp");
        let written = (|| -> Result<(), Error> {
            let mut output = directory.create(&temporary)?;
            production_zip::extract(&mut source, None, member, &mut output).map_err(Error::Zip)?;
            output.flush()?;
            drop(output);
            directory.rename(&temporary, &name)?;
            Ok(())
        })();
        if let Err(error) = written {
            let _ = directory.delete(&temporary);
            return Err(error);
        }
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
    let (number, extension) = name.split_once('.')?;
    if number.len() != 8
        || !number.bytes().all(|byte| byte.is_ascii_digit())
        || extension.is_empty()
    {
        return None;
    }
    number.parse::<usize>().ok()?.checked_sub(1)
}

fn page_name(index: usize, extension: &str) -> String {
    let index = i32::try_from(index).expect("generated page indices fit i32");
    page_filename(index, '0', extension).expect("ASCII digits are valid characters")
}

type ArchivePages = (Box<dyn ReadSeek>, Vec<(usize, String, ZipMember)>);

fn archive_pages(
    directory: &dyn Directory,
    gallery_id: i64,
) -> Result<Option<ArchivePages>, Error> {
    let Some(name) = find_archive(directory, gallery_id)? else {
        return Ok(None);
    };
    let mut source = directory.open_seekable(&name)?;
    let scan = production_zip::scan(&mut source, None, false).map_err(Error::Zip)?;
    let ZipScan::Complete(members) = scan else {
        return Err(Error::Zip(ProductionZipError::Limit));
    };
    let pages = page_members(&members)?;
    Ok(Some((source, pages)))
}

fn page_members(members: &[ZipMember]) -> Result<Vec<(usize, String, ZipMember)>, Error> {
    let mut pages = Vec::new();
    for member in members {
        if !member.regular || member.encrypted {
            continue;
        }
        let Some((number, extension)) = member.name.split_once('.') else {
            continue;
        };
        if number.len() != 8 || !number.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        let Ok(one_based) = number.parse::<usize>() else {
            continue;
        };
        let Some(index) = one_based.checked_sub(1) else {
            continue;
        };
        let extension = extension.to_ascii_lowercase();
        if extension.is_empty()
            || extension.len() > 16
            || !extension
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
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
