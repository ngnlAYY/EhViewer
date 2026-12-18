//! The download directories of a location as directories of one root document.

use std::io;
use std::sync::Arc;

use ehviewer_download::Location;
use ehviewer_spider::storage::Directory;

use super::{DocumentDirectory, DocumentStore, Kind, check_name};

/// The download directories under a root directory document.
///
/// A directory is the child directory of the root with that name.
pub struct DocumentLocation<S> {
    store: Arc<S>,
    root: String,
}

impl<S: DocumentStore> DocumentLocation<S> {
    /// Download directories under the directory document `root` of `store`.
    #[must_use]
    pub fn new(store: Arc<S>, root: impl Into<String>) -> Self {
        Self {
            store,
            root: root.into(),
        }
    }

    /// The identifier of the child directory called `dirname`.
    fn find(&self, dirname: &str) -> io::Result<Option<String>> {
        check_name(dirname)?;
        Ok(self
            .store
            .children(&self.root)?
            .into_iter()
            .find(|entry| entry.kind == Kind::Directory && entry.name == dirname)
            .map(|entry| entry.id))
    }
}

impl<S: DocumentStore + 'static> Location for DocumentLocation<S> {
    fn root(&self) -> io::Result<Option<Arc<dyn Directory>>> {
        Ok(self.store.is_directory(&self.root).then(|| {
            Arc::new(DocumentDirectory::new(
                Arc::clone(&self.store),
                self.root.clone(),
            )) as Arc<dyn Directory>
        }))
    }

    fn directories(&self) -> io::Result<Vec<String>> {
        if !self.store.is_directory(&self.root) {
            return Ok(Vec::new());
        }
        let mut names: Vec<String> = self
            .store
            .children(&self.root)?
            .into_iter()
            .filter(|entry| entry.kind == Kind::Directory)
            .map(|entry| entry.name)
            .collect();
        names.sort();
        Ok(names)
    }

    fn directory(&self, dirname: &str, create: bool) -> io::Result<Option<Arc<dyn Directory>>> {
        let id = match self.find(dirname)? {
            Some(id) => id,
            None if create => self.store.create_directory(&self.root, dirname)?,
            None => return Ok(None),
        };
        Ok(Some(Arc::new(DocumentDirectory::new(
            Arc::clone(&self.store),
            id,
        ))))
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
