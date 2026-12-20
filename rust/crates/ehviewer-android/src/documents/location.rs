//! The download directories of a location as directories of one root document.

use std::io;
use std::sync::Arc;

use ehviewer_download::Location;
use ehviewer_spider::storage::Directory;

use super::subdirectories::Subdirectories;
use super::{DocumentDirectory, DocumentStore, check_name};

/// The download directories under a root directory document.
///
/// A directory is the child directory of the root with that name. The
/// directories a listing of the root saw are remembered, so looking one up
/// lists the root only when the name is new or its directory has gone.
pub struct DocumentLocation<S> {
    directories: Subdirectories<S>,
}

impl<S: DocumentStore> DocumentLocation<S> {
    /// Download directories under the directory document `root` of `store`.
    #[must_use]
    pub fn new(store: Arc<S>, root: impl Into<String>) -> Self {
        Self {
            directories: Subdirectories::new(store, root.into()),
        }
    }

    /// The identifier of the child directory called `dirname`.
    fn find(&self, dirname: &str) -> io::Result<Option<String>> {
        check_name(dirname)?;
        self.directories.find(dirname)
    }

    fn is_root_there(&self) -> bool {
        self.directories
            .store()
            .is_directory(self.directories.root())
    }

    fn opened(&self, id: String) -> Arc<dyn Directory>
    where
        S: 'static,
    {
        Arc::new(DocumentDirectory::new(
            Arc::clone(self.directories.store()),
            id,
        ))
    }
}

impl<S: DocumentStore + 'static> Location for DocumentLocation<S> {
    fn root(&self) -> io::Result<Option<Arc<dyn Directory>>> {
        Ok(self
            .is_root_there()
            .then(|| self.opened(self.directories.root().to_owned())))
    }

    fn directories(&self) -> io::Result<Vec<String>> {
        if !self.is_root_there() {
            return Ok(Vec::new());
        }
        let mut names = self.directories.list()?;
        names.sort();
        Ok(names)
    }

    fn directory(&self, dirname: &str, create: bool) -> io::Result<Option<Arc<dyn Directory>>> {
        let id = match self.find(dirname)? {
            Some(id) => id,
            None if create => self.directories.create(dirname)?,
            None => return Ok(None),
        };
        Ok(Some(self.opened(id)))
    }

    fn remove(&self, dirname: &str) -> io::Result<()> {
        match self.find(dirname)? {
            Some(id) => self.directories.store().delete(&id),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
