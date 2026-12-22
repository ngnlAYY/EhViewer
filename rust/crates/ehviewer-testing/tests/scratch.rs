//! The scratch directories of a test thread.

use std::fs;
use std::thread;

use ehviewer_testing::scratch;

#[test]
fn a_directory_is_new_and_goes_with_its_thread() {
    let (first, second) = thread::spawn(|| {
        let (first, second) = (scratch(), scratch());
        assert_ne!(first, second);
        fs::write(first.join("file"), "text").unwrap();
        assert!(second.is_dir());
        (first, second)
    })
    .join()
    .unwrap();
    assert!(!first.exists());
    assert!(!second.exists());
}
