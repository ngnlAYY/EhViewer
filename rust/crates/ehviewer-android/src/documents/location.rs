//! The download directories of a location as directories of one root document.

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};

use ehviewer_download::Location;
use ehviewer_locks::Locked;
use ehviewer_spider::storage::Directory;

use super::{DocumentDirectory, DocumentStore, Kind, check_name};

/// The download directories under a root directory document.
///
/// A directory is the child directory of the root with that name. Looking a
/// name up costs a listing of the root, so the directories seen by the last
/// listing are remembered. A name found there is used once the store says its
/// document is still a directory, which is one query; a name that is not found
/// there, or whose document has gone, lists once more.
pub struct DocumentLocation<S> {
    store: Arc<S>,
    root: String,
    seen: Mutex<HashMap<String, String>>,
}

impl<S: DocumentStore> DocumentLocation<S> {
    /// Download directories under the directory document `root` of `store`.
    #[must_use]
    pub fn new(store: Arc<S>, root: impl Into<String>) -> Self {
        Self {
            store,
            root: root.into(),
            seen: Mutex::default(),
        }
    }

    /// Lists the root, remembers its directories and returns their names.
    fn list(&self) -> io::Result<Vec<String>> {
        let mut listed = HashMap::new();
        for entry in self.store.children(&self.root)? {
            if entry.kind == Kind::Directory {
                listed.entry(entry.name).or_insert(entry.id);
            }
        }
        let names = listed.keys().cloned().collect();
        *self.seen.locked() = listed;
        Ok(names)
    }

    /// The identifier of the child directory called `dirname`.
    fn find(&self, dirname: &str) -> io::Result<Option<String>> {
        check_name(dirname)?;
        let remembered = self.seen.locked().get(dirname).cloned();
        if let Some(id) = remembered
            && self.store.is_directory(&id)
        {
            return Ok(Some(id));
        }
        self.list()?;
        Ok(self.seen.locked().get(dirname).cloned())
    }

    fn opened(&self, id: String) -> Arc<dyn Directory>
    where
        S: 'static,
    {
        Arc::new(DocumentDirectory::new(Arc::clone(&self.store), id))
    }
}

impl<S: DocumentStore + 'static> Location for DocumentLocation<S> {
    fn root(&self) -> io::Result<Option<Arc<dyn Directory>>> {
        Ok(self
            .store
            .is_directory(&self.root)
            .then(|| self.opened(self.root.clone())))
    }

    fn directories(&self) -> io::Result<Vec<String>> {
        if !self.store.is_directory(&self.root) {
            return Ok(Vec::new());
        }
        let mut names = self.list()?;
        names.sort();
        Ok(names)
    }

    fn directory(&self, dirname: &str, create: bool) -> io::Result<Option<Arc<dyn Directory>>> {
        let id = match self.find(dirname)? {
            Some(id) => id,
            None if create => self.store.create_directory(&self.root, dirname)?,
            None => return Ok(None),
        };
        Ok(Some(self.opened(id)))
    }

    fn remove(&self, dirname: &str) -> io::Result<()> {
        match self.find(dirname)? {
            Some(id) => self.store.delete(&id),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
