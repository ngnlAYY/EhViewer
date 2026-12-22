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
/// the last listing are remembered: a name found there is used without
/// listing again, a name not found there lists once more. A remembered entry
/// that has gone from the store fails its call with
/// [`io::ErrorKind::NotFound`] and is forgotten.
///
/// A provider that fails a rename or delete after doing it is judged by the
/// listing that follows: a rename is done when the old name is gone and the
/// new one exists, a delete when the name is gone.
pub struct DocumentDirectory<S> {
    store: Arc<S>,
    id: String,
    entries: Mutex<HashMap<String, Entry>>,
}

impl<S: DocumentStore> DocumentDirectory<S> {
    /// The directory document `id` of `store`.
    #[must_use]
    pub fn new(store: Arc<S>, id: impl Into<String>) -> Self {
        Self {
            store,
            id: id.into(),
            entries: Mutex::default(),
        }
    }

    /// Lists the directory and remembers its entries.
    fn refresh(&self) -> io::Result<Vec<Entry>> {
        let children = self.store.children(&self.id)?;
        *self.entries.locked() = children
            .iter()
            .map(|entry| (entry.name.clone(), entry.clone()))
            .collect();
        Ok(children)
    }

    /// The file of that name, if there is one.
    fn find(&self, name: &str) -> io::Result<Option<Entry>> {
        check_name(name)?;
        let mut entry = self.entries.locked().get(name).cloned();
        if entry.is_none() {
            self.refresh()?;
            entry = self.entries.locked().get(name).cloned();
        }
        Ok(entry.filter(|entry| entry.kind == Kind::File))
    }

    fn forget(&self, name: &str) {
        self.entries.locked().remove(name);
    }

    fn remember(&self, name: &str, id: String) {
        self.entries.locked().insert(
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
        let id = if let Some(entry) = self.find(name)? {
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
        if let Some(target) = self.find(to)? {
            self.store.delete(&target.id)?;
            self.forget(to);
        }
        match self.store.rename(&source.id, to) {
            Ok(id) => {
                self.forget(from);
                self.remember(to, id);
                Ok(())
            }
            Err(error) => {
                if !self.listed(from)? && self.listed(to)? {
                    Ok(())
                } else {
                    Err(self.gone(from, error))
                }
            }
        }
    }

    fn delete(&self, name: &str) -> io::Result<()> {
        let Some(entry) = self.find(name)? else {
            return Ok(());
        };
        match self.store.delete(&entry.id) {
            Ok(()) => {
                self.forget(name);
                Ok(())
            }
            Err(error) => {
                if self.listed(name)? {
                    Err(error)
                } else {
                    Ok(())
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
