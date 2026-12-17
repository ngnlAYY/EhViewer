//! The licenses page's side of the host over memory.

use std::sync::Mutex;

use super::lock;
use crate::env::{Libraries, Library};

/// A list of libraries a test sets.
#[derive(Default)]
pub(crate) struct ScriptedLibraries {
    pub libraries: Mutex<Vec<Library>>,
}

impl Libraries for ScriptedLibraries {
    fn libraries(&self) -> Vec<Library> {
        lock(&self.libraries).clone()
    }
}
