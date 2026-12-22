//! One directory document as the spider's flat directory of files.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::sync::{Arc, Mutex};

use ehviewer_locks::Locked;
use ehviewer_spider::storage::{Directory, ReadSeek};

use super::{DocumentStore, Entry, Kind, check_name, mime_type};

/// A directory document of a store, addressed by file name.
///
/// Looking up a name costs a listing of the directory, so the entries seen by
/// the last listing are remembered, along with what this value creates, renames
/// and deletes. What other programs or values change meanwhile is met as
/// follows:
///
/// - A read ([`Directory::exists`], the opens, the source of a rename) and a
///   delete list once more for a name that is not remembered, so they find a
///   file added since.
/// - A write ([`Directory::create`] and the target of a rename) takes a name the
///   listing lacks to be free: writing a file costs no listing. Over a file
///   added since, a create leaves the provider to number the new document, and
///   a rename the provider refuses or answers with a numbered name lists again,
///   replaces that file and retries.
/// - A remembered entry that has gone from the store fails its call with
///   [`io::ErrorKind::NotFound`] and is forgotten.
/// - [`Directory::names`] always lists.
///
/// A provider that fails a rename or delete after doing it is judged by the
/// listing that follows: a rename is done when the old name is gone and the
/// new one exists, a delete when the name is gone.
pub struct DocumentDirectory<S> {
    store: Arc<S>,
    id: String,
    listing: Mutex<Listing>,
}

/// What is known of the directory.
#[derive(Default)]
struct Listing {
    entries: HashMap<String, Entry>,
    /// Whether the directory has been listed, so a name not among the entries
    /// was free then.
    complete: bool,
}

impl<S: DocumentStore> DocumentDirectory<S> {
    /// The directory document `id` of `store`.
    #[must_use]
    pub fn new(store: Arc<S>, id: impl Into<String>) -> Self {
        Self {
            store,
            id: id.into(),
            listing: Mutex::default(),
        }
    }

    /// Lists the directory and remembers its entries. The lock is held over the
    /// listing, so what a concurrent call writes is remembered after it.
    fn refresh(&self) -> io::Result<Vec<Entry>> {
        let mut listing = self.listing.locked();
        let children = self.store.children(&self.id)?;
        listing.entries = children
            .iter()
            .map(|entry| (entry.name.clone(), entry.clone()))
            .collect();
        listing.complete = true;
        Ok(children)
    }

    fn remembered(&self, name: &str) -> Option<Entry> {
        self.listing.locked().entries.get(name).cloned()
    }

    /// The file of that name, if there is one, to read or delete.
    fn find(&self, name: &str) -> io::Result<Option<Entry>> {
        check_name(name)?;
        let mut entry = self.remembered(name);
        if entry.is_none() {
            self.refresh()?;
            entry = self.remembered(name);
        }
        Ok(entry.filter(|entry| entry.kind == Kind::File))
    }

    /// The file a write to `name` replaces, if any: without a listing once
    /// there has been one.
    fn target(&self, name: &str) -> io::Result<Option<Entry>> {
        check_name(name)?;
        if !self.listing.locked().complete {
            self.refresh()?;
        }
        Ok(self
            .remembered(name)
            .filter(|entry| entry.kind == Kind::File))
    }

    /// Deletes the file `entry`.
    fn displace(&self, entry: &Entry) -> io::Result<()> {
        match self.store.delete(&entry.id) {
            Err(error) if self.listed(&entry.name)? => Err(error),
            _ => {
                self.forget(&entry.name);
                Ok(())
            }
        }
    }

    /// Renames the file `source` to the name `to`, which nothing remembered has,
    /// and returns the name the provider gave it.
    fn move_to(&self, source: &Entry, to: &str) -> io::Result<String> {
        let id = self.store.rename(&source.id, to)?;
        self.forget(&source.name);
        // A provider that does not tell is taken at its word.
        let name = match self.store.display_name(&id) {
            Ok(Some(name)) => name,
            Ok(None) | Err(_) => to.to_owned(),
        };
        self.remember(&name, id);
        Ok(name)
    }

    fn forget(&self, name: &str) {
        self.listing.locked().entries.remove(name);
    }

    fn remember(&self, name: &str, id: String) {
        self.listing.locked().entries.insert(
            name.to_owned(),
            Entry {
                name: name.to_owned(),
                id,
                kind: Kind::File,
            },
        );
    }

    fn require(&self, name: &str) -> io::Result<Entry> {
        self.find(name)?
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such file"))
    }

    /// Forgets `name` when the store says the document is gone.
    fn gone(&self, name: &str, error: io::Error) -> io::Error {
        if error.kind() == io::ErrorKind::NotFound {
            self.forget(name);
        }
        error
    }

    /// Lists again and reports whether the file `name` is there.
    fn listed(&self, name: &str) -> io::Result<bool> {
        Ok(self
            .refresh()?
            .iter()
            .any(|entry| entry.name == name && entry.kind == Kind::File))
    }
}

impl<S: DocumentStore> Directory for DocumentDirectory<S> {
    fn names(&self) -> io::Result<Vec<String>> {
        Ok(self
            .refresh()?
            .into_iter()
            .filter(|entry| entry.kind == Kind::File)
            .map(|entry| entry.name)
            .collect())
    }

    fn exists(&self, name: &str) -> io::Result<bool> {
        Ok(self.find(name)?.is_some())
    }

    fn open(&self, name: &str) -> io::Result<Box<dyn Read + Send>> {
        Ok(Box::new(self.open_seekable(name)?))
    }

    fn open_seekable(&self, name: &str) -> io::Result<Box<dyn ReadSeek>> {
        let entry = self.require(name)?;
        self.store.reader(&entry.id).map_err(|e| self.gone(name, e))
    }

    fn open_file(&self, name: &str) -> io::Result<Option<File>> {
        let entry = self.require(name)?;
        self.store.file(&entry.id).map_err(|e| self.gone(name, e))
    }

    fn create(&self, name: &str) -> io::Result<Box<dyn Write + Send>> {
        let id = if let Some(entry) = self.target(name)? {
            entry.id
        } else {
            let id = self.store.create_file(&self.id, name, mime_type(name))?;
            self.remember(name, id.clone());
            id
        };
        self.store.writer(&id).map_err(|e| self.gone(name, e))
    }

    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        check_name(to)?;
        let source = self.require(from)?;
        if from == to {
            return Ok(());
        }
        if let Some(target) = self.target(to)? {
            self.displace(&target)?;
        }
        let (name, refusal) = match self.move_to(&source, to) {
            Ok(name) if name == to => return Ok(()),
            Ok(name) => (name, None),
            Err(error) => (from.to_owned(), Some(error)),
        };
        let children = self.refresh()?;
        let file = |name: &str| {
            children
                .iter()
                .find(|entry| entry.name == name && entry.kind == Kind::File)
        };
        match (file(&name), file(to), refusal) {
            // Another program put a file there since the listing.
            (Some(source), Some(target), _) => {
                self.displace(target)?;
                self.move_to(source, to).map(drop)
            }
            (_, None, Some(error)) => Err(self.gone(from, error)),
            _ => Ok(()),
        }
    }

    fn delete(&self, name: &str) -> io::Result<()> {
        let Some(entry) = self.find(name)? else {
            return Ok(());
        };
        self.displace(&entry)
    }
}

#[cfg(test)]
mod tests;
