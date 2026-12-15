use std::path::{Path, PathBuf};

use super::{display_path, document_of, shown};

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

#[test]
fn a_document_uri_names_its_authority_and_last_document() {
    assert_eq!(
        document_of(
            "content://com.android.externalstorage.documents/tree/primary%3ADownload/document/primary%3ADownload%2FEhViewer"
        ),
        Some((
            "com.android.externalstorage.documents".to_owned(),
            "primary:Download/EhViewer".to_owned()
        ))
    );
    assert_eq!(
        document_of("content://media/document/1%2"),
        Some(("media".to_owned(), "1%2".to_owned()))
    );
    assert_eq!(
        document_of("content://auth/tree/primary%3A"),
        Some(("auth".to_owned(), "primary:".to_owned()))
    );
}

#[test]
fn a_uri_without_a_document_names_none() {
    assert_eq!(document_of("content://auth/other"), None);
    assert_eq!(document_of("not a uri"), None);
    assert_eq!(document_of("content:///tree/a"), None);
    assert_eq!(document_of("mailto:a@b"), None);
}

#[test]
fn a_location_is_shown_as_a_path_where_it_has_one() {
    let storage = Path::new(STORAGE);
    assert_eq!(
        shown("file:///sdcard/Download", storage, &caches()),
        "/sdcard/Download"
    );
    assert_eq!(
        shown(
            "content://com.android.externalstorage.documents/tree/primary%3ADownload/document/primary%3ADownload",
            storage,
            &caches()
        ),
        "/storage/emulated/0/Download"
    );
    assert_eq!(
        shown(
            "content://com.android.externalstorage.documents/tree/1234-ABCD%3AMusic",
            storage,
            &caches()
        ),
        "/storage/1234-ABCD/Music"
    );
    let unknown = "content://other.provider/tree/abc";
    assert_eq!(shown(unknown, storage, &caches()), unknown);
    assert_eq!(
        shown("content://x/tree/nowhere%3Aa", storage, &[]),
        "content://x/tree/nowhere%3Aa"
    );
}
