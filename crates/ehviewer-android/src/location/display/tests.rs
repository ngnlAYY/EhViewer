use std::path::{Path, PathBuf};

use super::display_path;

const STORAGE: &str = "/storage/emulated/0";

fn caches() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/storage/emulated/0/Android/data/app/cache"),
        PathBuf::from("/storage/1234-ABCD/Android/data/app/cache"),
    ]
}

#[test]
fn the_primary_volume_is_the_external_storage_directory() {
    assert_eq!(
        display_path(
            "com.android.externalstorage.documents",
            "primary:Download/EhViewer",
            Path::new(STORAGE),
            &caches()
        ),
        Some("/storage/emulated/0/Download/EhViewer".to_owned())
    );
}

#[test]
fn another_volume_is_found_in_the_cache_directories() {
    assert_eq!(
        display_path(
            "com.android.externalstorage.documents",
            "1234-ABCD:Books/x",
            Path::new(STORAGE),
            &caches()
        ),
        Some("/storage/1234-ABCD/Books/x".to_owned())
    );
}

#[test]
fn a_primary_document_of_another_provider_is_not_the_primary_volume() {
    assert_eq!(
        display_path("other", "primary:a", Path::new(STORAGE), &caches()),
        None
    );
}

#[test]
fn an_unknown_volume_or_a_bare_identifier_has_no_path() {
    assert_eq!(
        display_path("a", "9999-0000:x", Path::new(STORAGE), &caches()),
        None
    );
    assert_eq!(
        display_path("a", "raw", Path::new(STORAGE), &caches()),
        None
    );
}
