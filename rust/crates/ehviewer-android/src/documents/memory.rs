//! A [`DocumentStore`] in memory with switchable failures, for the tests.

use std::collections::HashMap;
use std::io::{self, Cursor, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ehviewer_locks::Locked;
use ehviewer_spider::storage::ReadSeek;

use super::{DocumentStore, Entry, Kind};

/// The identifier of the root directory.
pub(crate) const ROOT: &str = "root";

struct Node {
    parent: String,
    name: String,
    kind: Kind,
    mime: String,
    data: Arc<Mutex<Vec<u8>>>,
}

/// Documents in memory; identifiers are `root` and `doc-<n>`.
#[derive(Default)]
pub(crate) struct MemoryStore {
    nodes: Mutex<HashMap<String, Node>>,
    next: AtomicUsize,
    /// Every call fails with a permission error.
    pub(crate) revoked: AtomicBool,
    /// A rename changes the document, then reports a failure.
    pub(crate) rename_fails_after: AtomicBool,
    /// A rename fails and changes nothing.
    pub(crate) rename_fails: AtomicBool,
    /// A rename to a taken name fails instead of numbering the document.
    pub(crate) rename_refuses_taken: AtomicBool,
    /// A delete removes the document, then reports a failure.
    pub(crate) delete_fails_after: AtomicBool,
    /// A delete fails and changes nothing.
    pub(crate) delete_fails: AtomicBool,
    /// Listings made.
    pub(crate) listings: AtomicUsize,
}

/// A writer that appends to a document.
struct Appender(Arc<Mutex<Vec<u8>>>);

impl Write for Appender {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.0.locked().extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn denied() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "permission revoked")
}

/// `name`, numbered before its extension while a document of `parent` other
/// than `document` has it, as providers keep names unique.
fn free_name(nodes: &HashMap<String, Node>, parent: &str, name: &str, document: &str) -> String {
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    let mut free = name.to_owned();
    let mut number = 0;
    while nodes
        .iter()
        .any(|(id, node)| id != document && node.parent == parent && node.name == free)
    {
        number += 1;
        free = format!("{stem} ({number}).{extension}");
    }
    free
}

impl MemoryStore {
    fn check(&self) -> io::Result<()> {
        if self.revoked.load(Ordering::SeqCst) {
            Err(denied())
        } else {
            Ok(())
        }
    }

    fn insert(&self, parent: &str, name: &str, kind: Kind, mime: &str) -> io::Result<String> {
        self.check()?;
        let mut nodes = self.nodes.locked();
        let name = free_name(&nodes, parent, name, "");
        let id = format!("doc-{}", self.next.fetch_add(1, Ordering::SeqCst));
        nodes.insert(
            id.clone(),
            Node {
                parent: parent.to_owned(),
                name,
                kind,
                mime: mime.to_owned(),
                data: Arc::default(),
            },
        );
        Ok(id)
    }

    /// The content of a document.
    pub(crate) fn content(&self, id: &str) -> Vec<u8> {
        self.nodes.locked()[id].data.locked().clone()
    }

    /// The MIME type a document was created with.
    pub(crate) fn mime(&self, id: &str) -> String {
        self.nodes.locked()[id].mime.clone()
    }

    /// The identifier of the child of `parent` called `name`.
    pub(crate) fn find(&self, parent: &str, name: &str) -> Option<String> {
        self.nodes
            .locked()
            .iter()
            .find(|(_, node)| node.parent == parent && node.name == name)
            .map(|(id, _)| id.clone())
    }

    /// Removes a document behind the caller's back.
    pub(crate) fn remove(&self, id: &str) {
        self.nodes.locked().remove(id);
    }

    fn node_data(&self, document: &str) -> io::Result<Arc<Mutex<Vec<u8>>>> {
        self.check()?;
        let nodes = self.nodes.locked();
        let node = nodes
            .get(document)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such document"))?;
        Ok(Arc::clone(&node.data))
    }
}

impl DocumentStore for MemoryStore {
    fn children(&self, directory: &str) -> io::Result<Vec<Entry>> {
        self.check()?;
        self.listings.fetch_add(1, Ordering::SeqCst);
        Ok(self
            .nodes
            .locked()
            .iter()
            .filter(|(_, node)| node.parent == directory)
            .map(|(id, node)| Entry {
                name: node.name.clone(),
                id: id.clone(),
                kind: node.kind,
            })
            .collect())
    }

    fn is_directory(&self, document: &str) -> bool {
        document == ROOT
            || self
                .nodes
                .locked()
                .get(document)
                .is_some_and(|node| node.kind == Kind::Directory)
    }

    fn display_name(&self, document: &str) -> io::Result<Option<String>> {
        self.check()?;
        let nodes = self.nodes.locked();
        Ok(nodes.get(document).map(|node| node.name.clone()))
    }

    fn create_file(&self, directory: &str, name: &str, mime: &str) -> io::Result<String> {
        self.insert(directory, name, Kind::File, mime)
    }

    fn create_directory(&self, directory: &str, name: &str) -> io::Result<String> {
        self.insert(directory, name, Kind::Directory, "")
    }

    fn rename(&self, document: &str, name: &str) -> io::Result<String> {
        self.check()?;
        if self.rename_fails.load(Ordering::SeqCst) {
            return Err(io::Error::other("rename refused"));
        }
        let mut nodes = self.nodes.locked();
        let parent = nodes
            .get(document)
            .map(|node| node.parent.clone())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such document"))?;
        let free = free_name(&nodes, &parent, name, document);
        if free != name && self.rename_refuses_taken.load(Ordering::SeqCst) {
            return Err(io::Error::other("the name is taken"));
        }
        if let Some(node) = nodes.get_mut(document) {
            node.name = free;
        }
        if self.rename_fails_after.load(Ordering::SeqCst) {
            return Err(io::Error::other("rename reported a failure"));
        }
        Ok(document.to_owned())
    }

    fn delete(&self, document: &str) -> io::Result<()> {
        self.check()?;
        if self.delete_fails.load(Ordering::SeqCst) {
            return Err(io::Error::other("delete refused"));
        }
        let mut nodes = self.nodes.locked();
        // The storage provider throws an exception that names no missing file.
        if nodes.remove(document).is_none() {
            return Err(io::Error::other("no such document"));
        }
        let children: Vec<String> = nodes
            .iter()
            .filter(|(_, node)| node.parent == document)
            .map(|(id, _)| id.clone())
            .collect();
        for id in children {
            nodes.remove(&id);
        }
        if self.delete_fails_after.load(Ordering::SeqCst) {
            return Err(io::Error::other("delete reported a failure"));
        }
        Ok(())
    }

    fn reader(&self, document: &str) -> io::Result<Box<dyn ReadSeek>> {
        let data = self.node_data(document)?;
        let bytes = data.locked().clone();
        Ok(Box::new(Cursor::new(bytes)))
    }

    fn writer(&self, document: &str) -> io::Result<Box<dyn Write + Send>> {
        let data = self.node_data(document)?;
        data.locked().clear();
        Ok(Box::new(Appender(data)))
    }
}
