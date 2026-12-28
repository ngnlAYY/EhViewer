//! The stored pages of the earlier versions of a gallery: the page files of
//! their downloads, or the archives of the archived ones, found by page token.
//!
//! The tokens of a download come from its metadata file, else from the info
//! cache. Only pages whose token is known can be found. The downloads are only
//! read, and may be stopped, archived or deleted meanwhile: a page that is not
//! readable any more is an error of that page.
//!
//! [`compare`] judges before a download how many pages of a newer version
//! these stored pages cover, reading the tokens that are not stored from the
//! site.

use std::collections::{BTreeMap, HashMap};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use ehviewer_domain::download::DownloadState;
use ehviewer_locks::Locked;
use ehviewer_spider::page_tokens::is_page_token;
use ehviewer_spider::{BlobCache, Directory, StoredPage, StoredPages, stored_tokens};

use crate::archive::{self, Archive, Pages};
use crate::library::Library;

mod compare;
#[cfg(test)]
mod tests;

pub use compare::{CompareError, Newer, Pace, Turn, compare};

/// The pages of one download whose tokens are not known.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Untokened {
    /// The gallery of the download.
    pub gallery_id: i64,
    /// Its gallery token.
    pub token: String,
    /// The stored pages without a page token, from zero, ascending.
    pub pages: Vec<usize>,
}

/// The stored pages of the downloads of some versions of a gallery, as they
/// were when it was made. It reads files to be made and to copy, so it belongs
/// on a blocking thread.
pub struct StoredVersions {
    /// The nearest version first.
    versions: Vec<Version>,
    /// Page token to the `(position in `versions`, page)` that hold it, in
    /// that order.
    index: HashMap<String, Vec<(usize, usize)>>,
}

struct Version {
    gallery_id: i64,
    token: String,
    directory: Arc<dyn Directory>,
    /// The stored pages: the name of the page file, or `None` for a page of the
    /// archive, and the extension.
    pages: BTreeMap<usize, (Option<String>, String)>,
    /// The page tokens by page.
    tokens: BTreeMap<usize, String>,
    /// The archive, once a page of it was needed.
    archive: Mutex<Option<(Archive, Pages)>>,
}

impl StoredVersions {
    /// The stored pages of those of `versions` that are listed downloads, in
    /// that order, which is nearest first. A download that cannot be read is
    /// left out, and so are its pages that cannot.
    #[must_use]
    pub fn open(library: &Library, versions: &[i64], info_cache: &dyn BlobCache) -> Self {
        let versions = versions
            .iter()
            .filter_map(|&gallery_id| Version::open(library, gallery_id, info_cache))
            .collect();
        let mut stored = Self {
            versions,
            index: HashMap::new(),
        };
        stored.reindex();
        stored
    }

    /// No version.
    pub(crate) fn none() -> Self {
        Self {
            versions: Vec::new(),
            index: HashMap::new(),
        }
    }

    /// Whether no version has a stored page, with a known token or not.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.versions.iter().all(|version| version.pages.is_empty())
    }

    /// The downloads with pages whose tokens are not known.
    #[must_use]
    pub fn untokened(&self) -> Vec<Untokened> {
        self.versions
            .iter()
            .filter_map(|version| {
                let pages: Vec<usize> = version
                    .pages
                    .keys()
                    .copied()
                    .filter(|page| !version.tokens.contains_key(page))
                    .collect();
                (!pages.is_empty()).then(|| Untokened {
                    gallery_id: version.gallery_id,
                    token: version.token.clone(),
                    pages,
                })
            })
            .collect()
    }

    /// The download directory of one of the versions.
    pub(crate) fn directory(&self, gallery_id: i64) -> Option<Arc<dyn Directory>> {
        self.versions
            .iter()
            .find(|version| version.gallery_id == gallery_id)
            .map(|version| Arc::clone(&version.directory))
    }

    /// Takes page tokens of the download of `gallery_id` that were read
    /// elsewhere, by page from zero.
    pub fn learn(&mut self, gallery_id: i64, tokens: &BTreeMap<i32, String>) {
        for version in &mut self.versions {
            if version.gallery_id == gallery_id {
                version.tokens.extend(usable(tokens));
            }
        }
        self.reindex();
    }

    fn reindex(&mut self) {
        self.index.clear();
        for (position, version) in self.versions.iter().enumerate() {
            for page in version.pages.keys() {
                if let Some(token) = version.tokens.get(page) {
                    let holders = self.index.entry(token.clone()).or_default();
                    holders.push((position, *page));
                }
            }
        }
    }
}

impl StoredPages for StoredVersions {
    fn find(&self, token: &str) -> Vec<StoredPage> {
        let Some(holders) = self.index.get(&token.to_ascii_lowercase()) else {
            return Vec::new();
        };
        holders
            .iter()
            .filter_map(|&(position, page)| {
                let version = self.versions.get(position)?;
                let (_, extension) = version.pages.get(&page)?;
                Some(StoredPage {
                    gallery_id: version.gallery_id,
                    page,
                    extension: extension.clone(),
                })
            })
            .collect()
    }

    fn copy(&self, page: &StoredPage, out: &mut dyn Write) -> io::Result<()> {
        let version = self
            .versions
            .iter()
            .find(|version| version.gallery_id == page.gallery_id)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        version.copy(page.page, out)
    }
}

impl Version {
    fn open(library: &Library, gallery_id: i64, info_cache: &dyn BlobCache) -> Option<Self> {
        let item = library
            .item(gallery_id)
            .filter(|item| item.state != DownloadState::Invalid)?;
        let directory = match library.directory_of(&item) {
            Ok(directory) => directory?,
            Err(error) => {
                log::warn!("earlier download {gallery_id} not read: {error}");
                return None;
            }
        };
        let names = directory.names().unwrap_or_else(|error| {
            log::warn!("earlier download {gallery_id} not listed: {error}");
            Vec::new()
        });
        let mut pages = BTreeMap::new();
        for name in names {
            let Some((number, extension)) = archive::split_page_name(&name) else {
                continue;
            };
            let Some(page) = number.checked_sub(1) else {
                continue;
            };
            if archive::is_extension(extension) {
                let extension = extension.to_owned();
                pages.insert(page, (Some(name), extension));
            }
        }
        let archive = match archive::archive_pages(directory.as_ref(), gallery_id) {
            Ok(archive) => archive,
            Err(error) => {
                log::warn!("archive of earlier download {gallery_id} not read: {error}");
                None
            }
        };
        for (page, extension, _) in archive.iter().flat_map(|(_, members)| members) {
            pages
                .entry(*page)
                .or_insert_with(|| (None, extension.clone()));
        }
        let token = item.gallery.token;
        let tokens = stored_tokens(Some(directory.as_ref()), info_cache, gallery_id, &token);
        Some(Self {
            gallery_id,
            token,
            directory,
            pages,
            tokens: usable(&tokens).collect(),
            archive: Mutex::new(archive),
        })
    }

    /// The page file, else the page of the archive: the download may have been
    /// archived since its files were listed.
    fn copy(&self, page: usize, out: &mut dyn Write) -> io::Result<()> {
        if let Some((Some(name), _)) = self.pages.get(&page) {
            match self.directory.open(name) {
                Ok(mut file) => return io::copy(&mut file, out).map(drop),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        let mut held = self.archive.locked();
        if held.is_none() {
            *held = archive::archive_pages(self.directory.as_ref(), self.gallery_id)
                .map_err(io::Error::other)?;
        }
        let missing = || io::Error::from(io::ErrorKind::NotFound);
        let (zip, members) = held.as_mut().ok_or_else(missing)?;
        let (_, _, member) = members
            .iter()
            .find(|(index, _, _)| *index == page)
            .ok_or_else(missing)?;
        zip.extract(member, out).map(drop).map_err(io::Error::other)
    }
}

/// The entries that are a page and a page token, not a marker of a failed one.
fn usable(tokens: &BTreeMap<i32, String>) -> impl Iterator<Item = (usize, String)> {
    tokens.iter().filter_map(|(page, token)| {
        let page = usize::try_from(*page).ok()?;
        is_page_token(token).then(|| (page, token.to_ascii_lowercase()))
    })
}
