use std::path::Path;

use super::{NewImage, Placement, app_directory, picture_path, prepare_directory};

#[test]
fn a_pending_image_goes_below_the_scoped_directory() {
    let image = NewImage::new("1-2.png", true, Path::new("/storage/Pictures"), 99);
    assert_eq!(image.display_name, "1-2.png");
    assert_eq!(image.mime_type, "image/png");
    assert_eq!(image.date_added, 99);
    assert_eq!(
        image.placement,
        Placement::Pending {
            relative_path: "Pictures/EhViewer".to_owned()
        }
    );
}

#[test]
fn an_image_before_scoped_storage_has_its_path() {
    let image = NewImage::new("1-2.jpg", false, Path::new("/storage/Pictures"), 5);
    assert_eq!(image.mime_type, "image/jpeg");
    assert_eq!(
        image.placement,
        Placement::Shared {
            path: "/storage/Pictures/EhViewer/1-2.jpg".to_owned()
        }
    );
}

#[test]
fn picture_paths_follow_the_storage() {
    let pictures = Path::new("/storage/Pictures");
    assert_eq!(
        picture_path("a.jpg", true, pictures),
        "Pictures/EhViewer/a.jpg"
    );
    assert_eq!(
        picture_path("a.jpg", false, pictures),
        "/storage/Pictures/EhViewer/a.jpg"
    );
    assert_eq!(
        app_directory(pictures),
        Path::new("/storage/Pictures/EhViewer")
    );
}

#[test]
fn the_directory_is_created_once_and_reused() {
    let root = tempfile::tempdir().expect("temporary directory");
    let first = prepare_directory(root.path()).expect("created");
    assert!(first.is_dir());
    assert_eq!(prepare_directory(root.path()).expect("reused"), first);
}

#[test]
fn a_file_in_its_place_is_an_error() {
    let root = tempfile::tempdir().expect("temporary directory");
    std::fs::write(root.path().join("EhViewer"), b"x").expect("file");
    assert!(prepare_directory(root.path()).is_err());
}
