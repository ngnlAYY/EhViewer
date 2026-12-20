//! The child directories of a root document, remembered by name.

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};

use super::{DocumentStore, Kind, locked};

/// The directories directly under a root directory document.
///
/// Looking a name up costs a listing of the root, so the directories seen by
/// the last listing are remembered. A name found there is used once the store
/// says its document is still a directory, which is one query; a name that is
/// not found there, or whose document has gone, lists once more.
pub(crate) struct Subdirectories<S> {
    store: Arc<S>,
    root: String,
    seen: Mutex<HashMap<String, String>>,
}

impl<S: DocumentStore> Subdirectories<S> {
    /// The directories under the directory document `root` of `store`.
    pub(crate) fn new(store: Arc<S>, root: String) -> Self {
        Self {
            store,
            root,
            seen: Mutex::default(),
        }
    }

    /// The store of the root.
    pub(crate) fn store(&self) -> &Arc<S> {
        &self.store
    }

    /// The directory document the directories are under.
    pub(crate) fn root(&self) -> &str {
        &self.root
    }

    /// Lists the root, remembers its directories and returns their names.
    pub(crate) fn list(&self) -> io::Result<Vec<String>> {
        let mut listed = HashMap::new();
        for entry in self.store.children(&self.root)? {
            if entry.kind == Kind::Directory {
                listed.entry(entry.name).or_insert(entry.id);
            }
        }
        let names = listed.keys().cloned().collect();
        *locked(&self.seen) = listed;
        Ok(names)
    }

    /// The identifier of the directory called `name`, if there is one.
    pub(crate) fn find(&self, name: &str) -> io::Result<Option<String>> {
        let remembered = locked(&self.seen).get(name).cloned();
        if let Some(id) = remembered
            && self.store.is_directory(&id)
        {
            return Ok(Some(id));
        }
        self.list()?;
        Ok(locked(&self.seen).get(name).cloned())
    }

    /// Creates the directory called `name` and returns its identifier.
    pub(crate) fn create(&self, name: &str) -> io::Result<String> {
        self.store.create_directory(&self.root, name)
    }
}
