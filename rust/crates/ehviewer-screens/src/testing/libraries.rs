use std::sync::Mutex;

use crate::env::{Libraries, Library};
use ehviewer_locks::Locked;

#[derive(Default)]
pub(crate) struct ScriptedLibraries {
    pub libraries: Mutex<Vec<Library>>,
}

impl Libraries for ScriptedLibraries {
    fn libraries(&self) -> Vec<Library> {
        self.libraries.locked().clone()
    }
}
