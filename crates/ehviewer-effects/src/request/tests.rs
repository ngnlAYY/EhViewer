use super::{Permission, Uri};

#[test]
fn an_address_keeps_its_text() {
    let uri = Uri::new("content://a/b");
    assert_eq!(uri.as_str(), "content://a/b");
    assert_eq!(uri, Uri::new(String::from("content://a/b")));
}

#[test]
fn permissions_have_their_platform_names() {
    assert_eq!(
        Permission::StorageWrite.name(),
        "android.permission.WRITE_EXTERNAL_STORAGE"
    );
    assert_eq!(
        Permission::Notifications.name(),
        "android.permission.POST_NOTIFICATIONS"
    );
}
