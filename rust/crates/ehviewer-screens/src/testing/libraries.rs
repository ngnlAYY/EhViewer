//! The licenses page's side of the host over memory.

use std::sync::Mutex;

use crate::env::{Libraries, Library};
use ehviewer_locks::Locked;

/// A list of libraries a test sets.
#[derive(Default)]
pub(crate) struct ScriptedLibraries {
    pub libraries: Mutex<Vec<Library>>,
}

impl Libraries for ScriptedLibraries {
    fn libraries(&self) -> Vec<Library> {
        self.libraries.locked().clone()
    }
}
