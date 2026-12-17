use std::path::PathBuf;

use super::{authority, file_of};

#[test]
fn the_authority_is_the_package_with_the_provider_suffix() {
    assert_eq!(
        authority("moe.tarsin.ehviewer"),
        "moe.tarsin.ehviewer.fileprovider"
    );
}

#[test]
fn only_a_file_address_names_a_file() {
    assert_eq!(
        file_of("file:///cache/temp/Title%20-%201.png"),
        Some(PathBuf::from("/cache/temp/Title - 1.png"))
    );
    assert_eq!(file_of("content://media/external/images/1"), None);
    assert_eq!(file_of("file://remote/share/a.png"), None);
    assert_eq!(file_of("not an address"), None);
}
