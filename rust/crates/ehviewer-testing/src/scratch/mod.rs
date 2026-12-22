//! Directories a test writes to.

use std::cell::RefCell;
use std::path::PathBuf;

use tempfile::TempDir;

thread_local! {
    #[cfg_attr(
        target_os = "android",
        allow(
            clippy::missing_const_for_thread_local,
            reason = "the OS-backed expansion hides the const block from the lint"
        )
    )]
    static DIRECTORIES: RefCell<Vec<TempDir>> = const { RefCell::new(Vec::new()) };
}

/// A new, empty directory that is removed when the calling thread ends. Each
/// test runs on a thread of its own, so the directory lives as long as the
/// test, whichever of its values still use it.
///
/// # Panics
///
/// Panics when the directory cannot be created.
#[must_use]
pub fn scratch() -> PathBuf {
    let directory = tempfile::tempdir().expect("a scratch directory");
    let path = directory.path().to_owned();
    DIRECTORIES.with_borrow_mut(|directories| directories.push(directory));
    path
}
