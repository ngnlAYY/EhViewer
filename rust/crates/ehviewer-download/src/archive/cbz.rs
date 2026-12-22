//! Writing and checking the CBZ of a download directory.

use std::collections::HashMap;
use std::io::{Read, Write};

use ehviewer_archive::validate_generated_cbz;
use ehviewer_archive::writer::{CbzEntry, write_generated_cbz};
use ehviewer_domain::download_files::page_filename;
use ehviewer_domain::file_rules;
use ehviewer_spider::Directory;

use super::{COMIC_INFO_FILE, Error};

/// The suffix of a page that is still being written.
const TEMP_SUFFIX: &str = ".tmp";

/// The file name of page `index` (from zero) with `extension`.
pub(super) fn page_name(index: usize, extension: &str) -> String {
    let index = i32::try_from(index).unwrap_or(i32::MAX);
    page_filename(index, '0', extension).expect("ASCII digits are valid characters")
}

/// The stored file of each of the first `pages` pages, in page order.
///
/// # Errors
/// [`Error::PageMissing`] for a page without a final file, and any failure
/// to list the directory.
pub fn page_files(directory: &dyn Directory, pages: usize) -> Result<Vec<String>, Error> {
    let names = directory.names()?;
    let mut by_head: HashMap<&str, &String> = HashMap::new();
    for name in names.iter().filter(|name| !name.ends_with(TEMP_SUFFIX)) {
        if let Some(dot) = name.find('.') {
            by_head.entry(&name[..=dot]).or_insert(name);
        }
    }
    (0..pages)
        .map(|index| {
            by_head
                .get(page_name(index, "").as_str())
                .map(|name| (*name).clone())
                .ok_or(Error::PageMissing(index))
        })
        .collect()
}

/// Writes the CBZ of the first `pages` pages and `ComicInfo.xml` to `output`.
pub(super) fn write(
    directory: &dyn Directory,
    output: impl Write,
    pages: usize,
) -> Result<(), Error> {
    let mut entries: Vec<CbzEntry<Box<dyn Read + Send>>> = Vec::with_capacity(pages + 1);
    for (index, file) in page_files(directory, pages)?.iter().enumerate() {
        let extension = file_rules::extension(file)
            .unwrap_or_default()
            .to_lowercase();
        entries.push(CbzEntry::new(
            page_name(index, &extension),
            directory.open(file)?,
        ));
    }
    entries.push(CbzEntry::new(
        COMIC_INFO_FILE,
        directory.open(COMIC_INFO_FILE)?,
    ));
    let (mut output, _) = write_generated_cbz(output, entries, pages).map_err(Error::Write)?;
    output.flush()?;
    Ok(())
}

/// Checks the archive `name` against the `pages` it must hold.
pub(super) fn validate(directory: &dyn Directory, name: &str, pages: usize) -> Result<(), Error> {
    validate_generated_cbz(directory.open_seekable(name)?, pages)
        .map(drop)
        .map_err(Error::Validate)
}

/// Splits a page file name, eight digits, a dot and an extension, into its
/// one-based number and everything after the dot.
pub(super) fn split_page_name(name: &str) -> Option<(usize, &str)> {
    let (number, extension) = name.split_once('.')?;
    if number.len() != 8 || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some((number.parse().ok()?, extension))
}

/// Whether `extension` is one to sixteen word characters.
pub(crate) fn is_extension(extension: &str) -> bool {
    !extension.is_empty() && extension.len() <= 16 && is_word(extension)
}

fn is_word(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// Whether a file name is a stored page: a page name with an extension of
/// three or four word characters.
pub(super) fn is_page_file(name: &str) -> bool {
    split_page_name(name)
        .is_some_and(|(_, extension)| (3..=4).contains(&extension.len()) && is_word(extension))
}
