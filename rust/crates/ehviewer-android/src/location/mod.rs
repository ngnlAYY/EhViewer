//! The download location: an app-private directory or a document tree the
//! user granted, and the rules for choosing and checking one.

use std::io;
use std::path::{Path, PathBuf};

use crate::documents::{DocumentStore, FileStore};

pub mod display;

/// The name of the file that proves a location is writable.
const PROBE: &str = ".ehviewer-probe";

/// A document tree the user granted, with the directory document at its root.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tree {
    /// The tree URI the grant was made on.
    pub uri: String,
    /// The identifier of the tree's root directory document.
    pub root: String,
}

/// Where galleries are downloaded.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Location {
    /// A directory of the file system, reached by path.
    Directory(PathBuf),
    /// A document tree reached through the Storage Access Framework.
    Tree(Tree),
}

impl Location {
    /// The identifier of the root directory in its [`DocumentStore`].
    #[must_use]
    pub fn root(&self) -> String {
        match self {
            Self::Directory(path) => path.to_string_lossy().into_owned(),
            Self::Tree(tree) => tree.root.clone(),
        }
    }
}

/// The grants of document trees the application holds.
pub trait Permissions {
    /// Takes a persistable read and write grant on a tree URI.
    ///
    /// # Errors
    /// Any failure to take it, including a URI that offers no persistable grant.
    fn take(&self, tree: &str) -> io::Result<()>;

    /// Releases the grant on a tree URI.
    ///
    /// # Errors
    /// Any failure to release.
    fn release(&self, tree: &str) -> io::Result<()>;

    /// The tree URIs with a persisted read and write grant.
    ///
    /// # Errors
    /// Any failure to read the grants.
    fn held(&self) -> io::Result<Vec<String>>;

    /// The identifier of the root directory document of a tree URI.
    ///
    /// # Errors
    /// A URI that is not a tree.
    fn root(&self, tree: &str) -> io::Result<String>;
}

/// What a location is now.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    /// The directory exists and, for a tree, its grant is held.
    Usable,
    /// The grant of the tree is no longer held.
    PermissionLost,
    /// The directory does not exist.
    Missing,
}

/// Proves `root` accepts new files by creating and deleting one.
fn probe(store: &impl DocumentStore, root: &str) -> io::Result<()> {
    let id = store.create_file(root, PROBE, "application/octet-stream")?;
    store.delete(&id)
}

/// Makes the document tree `tree` the location.
///
/// The grant is taken, the root must be a directory and accept a new file,
/// and then the grants on every other tree are released, so exactly one stays.
/// A tree that fails any step does not stay granted unless it was before, and
/// the grants of the other trees are untouched.
///
/// # Errors
/// The failure of the step that was refused, or [`io::ErrorKind::NotADirectory`]
/// when the root is not a directory.
pub fn choose_tree(
    permissions: &impl Permissions,
    store: &impl DocumentStore,
    tree: &str,
) -> io::Result<Location> {
    let before = permissions.held()?;
    permissions.take(tree)?;
    let checked = permissions.root(tree).and_then(|root| {
        if !store.is_directory(&root) {
            return Err(io::Error::new(
                io::ErrorKind::NotADirectory,
                "the root of the tree is not a directory",
            ));
        }
        probe(store, &root)?;
        Ok(root)
    });
    match checked {
        Ok(root) => {
            for other in before.iter().filter(|other| other.as_str() != tree) {
                permissions.release(other)?;
            }
            Ok(Location::Tree(Tree {
                uri: tree.to_owned(),
                root,
            }))
        }
        Err(error) => {
            if !before.iter().any(|held| held == tree) {
                // The grant is dropped; the failure that matters is the check.
                let _ = permissions.release(tree);
            }
            Err(error)
        }
    }
}

/// Makes the directory at `path` the location, creating it when it is missing.
///
/// # Errors
/// Any failure to create it, or when it does not accept a new file.
pub fn choose_directory(path: &Path) -> io::Result<Location> {
    std::fs::create_dir_all(path)?;
    probe(&FileStore, &path.to_string_lossy())?;
    Ok(Location::Directory(path.to_owned()))
}

/// Whether the location can be used now.
#[must_use]
pub fn status(
    permissions: &impl Permissions,
    store: &impl DocumentStore,
    location: &Location,
) -> Status {
    let directory = match location {
        Location::Directory(path) => path.is_dir(),
        Location::Tree(tree) => {
            let held = permissions
                .held()
                .is_ok_and(|trees| trees.contains(&tree.uri));
            if !held {
                return Status::PermissionLost;
            }
            store.is_directory(&tree.root)
        }
    };
    if directory {
        Status::Usable
    } else {
        Status::Missing
    }
}

#[cfg(test)]
mod tests;
