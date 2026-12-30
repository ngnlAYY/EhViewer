//! Where the pages of a gallery live: the download directory, with its
//! `.tmp` files, and the read cache.

mod reuse;
mod sink;

use std::collections::BTreeSet;
use std::io;
use std::ops::Bound;
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::download_files::page_filename;
use ehviewer_domain::file_rules;
use ehviewer_net::cache_keys::image_key;

pub(crate) use sink::Sink;

use crate::event::Mode;
use crate::storage::{BlobCache, Directory, Downloads, TEMP_SUFFIX, replace_file};
use ehviewer_locks::Locked;

/// A stored page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PageImage {
    /// The file extension of the image.
    pub extension: String,
    /// The image bytes.
    pub data: Vec<u8>,
}

struct State {
    directory: Option<Arc<dyn Directory>>,
    mode: Mode,
    names: Option<BTreeSet<String>>,
    /// Counts the changes of the mode and the directory.
    epoch: u64,
    /// Counts the directories the den was made to let go of.
    forgotten: u64,
}

pub(crate) struct Den {
    gid: i64,
    downloads: Arc<dyn Downloads>,
    cache: Arc<dyn BlobCache>,
    state: std::sync::Mutex<State>,
    /// Held while a finished page replaces the files of its page, so that of
    /// two images of one page the later one stays, and while a cached page is
    /// copied into the directory.
    replacing: std::sync::Mutex<()>,
}

impl Den {
    pub(crate) fn new(gid: i64, downloads: Arc<dyn Downloads>, cache: Arc<dyn BlobCache>) -> Self {
        Self {
            gid,
            downloads,
            cache,
            state: std::sync::Mutex::new(State {
                directory: None,
                mode: Mode::Read,
                names: None,
                epoch: 0,
                forgotten: 0,
            }),
            replacing: std::sync::Mutex::new(()),
        }
    }

    fn key(&self, index: usize) -> String {
        image_key(self.gid, signed(index))
    }

    pub(crate) fn directory(&self) -> Option<Arc<dyn Directory>> {
        self.state.locked().directory.clone()
    }

    /// Looks up the download directory without creating it. What was looked up
    /// while the den let go of a directory is not taken.
    pub(crate) fn find_directory(&self, gallery: &GalleryItemSummary) -> io::Result<()> {
        let forgotten = self.forgotten();
        let directory = self.downloads.directory(gallery, false)?;
        let mut state = self.state.locked();
        if state.forgotten == forgotten {
            state.publish(directory);
        }
        Ok(())
    }

    /// Switches the mode. Download mode makes the download directory first and
    /// publishes both at once, so a download always has a directory; when it
    /// cannot be made, or the den lets go of a directory meanwhile, the mode
    /// stays.
    pub(crate) fn set_mode(&self, mode: Mode, gallery: &GalleryItemSummary) -> io::Result<()> {
        let forgotten = self.forgotten();
        let new_directory = if mode == Mode::Download && self.directory().is_none() {
            let directory = self.downloads.directory(gallery, true)?;
            Some(directory.ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?)
        } else {
            None
        };
        let mut state = self.state.locked();
        if mode == Mode::Download && state.forgotten != forgotten {
            return Err(removed());
        }
        if new_directory.is_some() {
            state.publish(new_directory);
        }
        if state.mode != mode {
            state.mode = mode;
            state.epoch += 1;
        }
        Ok(())
    }

    /// Lets go of the download directory, which is about to be removed: no
    /// directory, no file names, read mode. A page file that is still being
    /// written is not completed there.
    pub(crate) fn forget_directory(&self) {
        let _replacing = self.replacing.locked();
        let mut state = self.state.locked();
        state.publish(None);
        state.mode = Mode::Read;
        state.forgotten += 1;
    }

    /// Changes whenever the mode or the directory does.
    pub(crate) fn epoch(&self) -> u64 {
        self.state.locked().epoch
    }

    /// Changes whenever the den lets go of a directory.
    pub(crate) fn forgotten(&self) -> u64 {
        self.state.locked().forgotten
    }

    /// Whether pages are being stored in the download directory.
    pub(crate) fn downloading(&self) -> bool {
        let state = self.state.locked();
        state.mode == Mode::Download && state.directory.is_some()
    }

    /// Whether the read cache holds the page.
    pub(crate) fn cached(&self, index: usize) -> bool {
        self.cache.contains(&self.key(index))
    }

    /// Whether the page is stored. In read mode the read cache counts; in
    /// download mode a cached page is copied into the directory first.
    pub(crate) fn contains(&self, index: usize) -> io::Result<bool> {
        let mode = self.state.locked().mode;
        match mode {
            Mode::Read => self.find_stored(index),
            Mode::Download => Ok(self.in_directory(index)? || self.copy_from_cache(index)),
        }
    }

    /// [`Den::contains`] by looking only: in download mode a page that is just
    /// cached is not stored, and nothing is copied.
    pub(crate) fn find_stored(&self, index: usize) -> io::Result<bool> {
        let cached = self.state.locked().mode == Mode::Read && self.cached(index);
        Ok(cached || self.in_directory(index)?)
    }

    fn in_directory(&self, index: usize) -> io::Result<bool> {
        Ok(self.find_file(index, false)?.is_some())
    }

    /// The name of the file of a page: a final one, or a temporary one.
    fn find_file(&self, index: usize, temp: bool) -> io::Result<Option<String>> {
        let head = page_name(index, "");
        let mut state = self.state.locked();
        Ok(names(&mut state)?
            .range::<str, _>((Bound::Included(head.as_str()), Bound::Unbounded))
            .take_while(|name| name.starts_with(&head))
            .find(|name| name.ends_with(TEMP_SUFFIX) == temp)
            .cloned())
    }

    fn copy_from_cache(&self, index: usize) -> bool {
        // Held from the look for a file to the rename, so that a page stored
        // meanwhile is not replaced by the cached one.
        let _replacing = self.replacing.locked();
        let Some(directory) = self.directory() else {
            return false;
        };
        let copy = || -> io::Result<bool> {
            if self.in_directory(index)? {
                return Ok(true);
            }
            let Some(blob) = self.cache.read(&self.key(index))? else {
                return Ok(false);
            };
            let name = page_name(index, &blob.tag);
            // A copy that stops part way must not leave a file of the page's
            // name, which would count as the page.
            replace_file(directory.as_ref(), &name, &blob.data)?;
            if let Some(names) = self.state.locked().names_of(&directory) {
                names.insert(name);
            }
            Ok(true)
        };
        copy().unwrap_or_else(|error| {
            log::warn!("cached page {index} not copied: {error}");
            false
        })
    }

    /// Opens the place the next image of a page is written to: the download
    /// directory, else the read cache in read mode, else nowhere.
    pub(crate) fn open_sink(&self, index: usize, extension: &str) -> io::Result<Option<Sink>> {
        let (directory, mode) = {
            let state = self.state.locked();
            (state.directory.clone(), state.mode)
        };
        if let Some(directory) = directory {
            let name = page_name(index, extension);
            let temp = format!("{name}{TEMP_SUFFIX}");
            let writer = directory.create(&temp)?;
            let mut state = self.state.locked();
            if state.holds(&directory) {
                names(&mut state)?.insert(temp.clone());
            }
            drop(state);
            let key = self.key(index);
            return Ok(Some(Sink::file(directory, temp, name, key, writer)));
        }
        if mode == Mode::Read {
            return Ok(Some(Sink::cache(self.key(index), extension.to_owned())));
        }
        Ok(None)
    }

    /// Completes a page: a temporary file replaces the page's final files, of
    /// whatever extension, and the page's read-cache entry, or the bytes enter
    /// the read cache.
    pub(crate) fn finish(&self, sink: Sink) -> io::Result<()> {
        match sink.finish()? {
            sink::Finished::File {
                directory,
                temp,
                name,
                key,
            } => {
                let _replacing = self.replacing.locked();
                if !self.state.locked().holds(&directory) {
                    return Err(removed());
                }
                // A file system that ignores case takes a name that differs
                // only in case for `name` itself: after the rename, deleting
                // it would delete the new image.
                let (same, others): (Vec<_>, Vec<_>) = self
                    .other_files(&name)?
                    .into_iter()
                    .partition(|old| old.eq_ignore_ascii_case(&name));
                self.delete_replaced(directory.as_ref(), &same);
                directory.rename(&temp, &name)?;
                // Deleting can be slow, so lookups find the new file first.
                if let Some(names) = self.state.locked().names.as_mut() {
                    names.remove(&temp);
                    for old in &others {
                        names.remove(old);
                    }
                    names.insert(name);
                }
                // The cache would be read ahead of the stored file.
                self.cache.remove(&key);
                self.delete_replaced(directory.as_ref(), &others);
                Ok(())
            }
            sink::Finished::Cache {
                key,
                extension,
                data,
            } => self.cache.write(&key, &extension, &data),
        }
    }

    /// The final files of the page that `name` is a file of, without `name`: the
    /// page number and a dot, then one extension. A temporary file is none.
    fn other_files(&self, name: &str) -> io::Result<Vec<String>> {
        let head = name.split_inclusive('.').next().unwrap_or(name);
        let mut state = self.state.locked();
        Ok(names(&mut state)?
            .range::<str, _>((Bound::Included(head), Bound::Unbounded))
            .take_while(|other| other.starts_with(head))
            .filter(|other| {
                let extension = &other[head.len()..];
                !extension.is_empty()
                    && extension.bytes().all(is_extension_byte)
                    && !other.ends_with(TEMP_SUFFIX)
                    && *other != name
            })
            .cloned()
            .collect())
    }

    /// Deletes files a new image of their page replaces; one that cannot be
    /// deleted is logged and stays listed, so that the next store deletes it.
    fn delete_replaced(&self, directory: &dyn Directory, replaced: &[String]) {
        for name in replaced {
            let deleted = directory.delete(name);
            if let Some(names) = self.state.locked().names.as_mut() {
                match &deleted {
                    Ok(()) => names.remove(name),
                    Err(_) => names.insert(name.clone()),
                };
            }
            if let Err(error) = deleted {
                log::warn!("replaced page file {name} not removed: {error}");
            }
        }
    }

    /// Removes the cache entry and the temporary file of a page; failures are
    /// logged.
    pub(crate) fn remove_intermediate(&self, index: usize) {
        self.cache.remove(&self.key(index));
        let removed = self.find_file(index, true).and_then(|found| {
            let Some(name) = found else {
                return Ok(());
            };
            let directory = self.directory();
            if let Some(directory) = directory {
                directory.delete(&name)?;
            }
            if let Some(names) = self.state.locked().names.as_mut() {
                names.remove(&name);
            }
            Ok(())
        });
        if let Err(error) = removed {
            log::warn!("temporary file of page {index} not removed: {error}");
        }
    }

    pub(crate) fn page_image(&self, index: usize) -> io::Result<PageImage> {
        let mode = self.state.locked().mode;
        if mode == Mode::Read
            && let Some(blob) = self.cache.read(&self.key(index))?
        {
            return Ok(PageImage {
                extension: blob.tag,
                data: blob.data,
            });
        }
        let (name, data) = self.read_file(index)?.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("Source {index} not found!"),
            )
        })?;
        Ok(PageImage {
            extension: file_rules::extension(&name).unwrap_or_default().to_owned(),
            data,
        })
    }

    /// The extension of a stored page: the cache entry's, else the file's.
    pub(crate) fn extension(&self, index: usize) -> Option<String> {
        if let Some(tag) = self.cache.tag(&self.key(index)) {
            return Some(tag);
        }
        let name = self.find_file(index, false).ok().flatten()?;
        file_rules::extension(&name).map(str::to_owned)
    }

    /// Copies a stored page to `out`: the cache entry first, then the file.
    pub(crate) fn save_to(&self, index: usize, out: &mut dyn io::Write) -> bool {
        let data = match self.cache.read(&self.key(index)) {
            Ok(Some(blob)) => Some(blob.data),
            Ok(None) => self.read_file(index).ok().flatten().map(|(_, data)| data),
            Err(error) => {
                log::warn!("cached page {index} not read: {error}");
                return false;
            }
        };
        data.is_some_and(|data| out.write_all(&data).is_ok())
    }

    fn read_file(&self, index: usize) -> io::Result<Option<(String, Vec<u8>)>> {
        let Some(name) = self.find_file(index, false)? else {
            return Ok(None);
        };
        let Some(directory) = self.directory() else {
            return Ok(None);
        };
        let data = directory.read_file(&name)?;
        Ok(Some((name, data)))
    }
}

impl State {
    /// Takes another directory, whose files are listed anew.
    fn publish(&mut self, directory: Option<Arc<dyn Directory>>) {
        self.directory = directory;
        self.names = None;
        self.epoch += 1;
    }

    fn holds(&self, directory: &Arc<dyn Directory>) -> bool {
        self.directory
            .as_ref()
            .is_some_and(|held| Arc::ptr_eq(held, directory))
    }

    /// The listed names, when they are those of `directory`.
    fn names_of(&mut self, directory: &Arc<dyn Directory>) -> Option<&mut BTreeSet<String>> {
        let held = self.holds(directory);
        self.names.as_mut().filter(|_| held)
    }
}

/// The error of a directory that the den has let go of.
fn removed() -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        "the download directory was removed",
    )
}

/// Whether a file extension may hold `byte`.
fn is_extension_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"_-()%".contains(&byte)
}

/// The names of the files of the download directory, listed on first use.
fn names(state: &mut State) -> io::Result<&mut BTreeSet<String>> {
    if state.names.is_none() {
        let listed = match &state.directory {
            Some(directory) => directory.names()?,
            None => Vec::new(),
        };
        state.names = Some(listed.into_iter().collect());
    }
    Ok(state.names.get_or_insert_with(BTreeSet::new))
}

/// The file name of page `index` (from zero) with `extension`.
pub(crate) fn page_name(index: usize, extension: &str) -> String {
    page_filename(signed(index), '0', extension).expect("ASCII digits are valid characters")
}

pub(crate) fn signed(index: usize) -> i32 {
    i32::try_from(index).unwrap_or(i32::MAX)
}

/// The file extension a response URL names, or `jpg` when it names none.
pub(crate) fn extension_of(url: &str) -> String {
    let mut url = url;
    if let Some(at) = url.rfind('#').filter(|at| *at > 0) {
        url = &url[..at];
    }
    if let Some(at) = url.rfind('?').filter(|at| *at > 0) {
        url = &url[..at];
    }
    let file = url.rsplit('/').next().unwrap_or(url);
    let valid = !file.is_empty()
        && file
            .bytes()
            .all(|byte| byte == b'.' || is_extension_byte(byte));
    match file.rsplit_once('.') {
        Some((_, extension)) if valid && !extension.is_empty() => extension.to_owned(),
        _ => "jpg".to_owned(),
    }
}

#[cfg(test)]
mod tests;
