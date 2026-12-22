use std::io;
use std::path::Path;

use super::{Effects, Error, Unsupported};
use crate::gallery::NewImage;
use crate::language::AppLanguage;
use crate::request::{Permission, Request, Uri};

#[test]
fn an_unsupported_host_performs_nothing() {
    let host = Unsupported;
    assert_eq!(
        host.perform(Request::OpenUrl("https://e-hentai.org".to_owned())),
        Err(Error::Unsupported)
    );
    let image = NewImage::new("a.jpg", true, Path::new("/p"), 0);
    let uri = Uri::new("content://x");
    assert_eq!(host.insert_image(&image), Err(Error::Unsupported));
    assert_eq!(host.publish_image(&uri), Err(Error::Unsupported));
    assert_eq!(host.delete_image(&uri), Err(Error::Unsupported));
    assert_eq!(
        host.open_for_write(&uri).expect_err("unsupported").kind(),
        io::ErrorKind::Unsupported
    );
    assert_eq!(host.display_name(&uri), None);
    assert_eq!(
        host.open_for_read(&uri).expect_err("unsupported").kind(),
        io::ErrorKind::Unsupported
    );
    assert_eq!(
        host.delete_document(&uri).expect_err("unsupported").kind(),
        io::ErrorKind::Unsupported
    );
}

#[test]
fn an_unsupported_host_answers_queries_with_nothing() {
    let host = Unsupported;
    assert!(!host.authentication_supported());
    assert_eq!(host.clipboard_url(), None);
    assert!(!host.metered_network());
    assert_eq!(host.app_language(), AppLanguage::System);
    assert_eq!(host.bars_visible(), None);
    assert!(!host.permission_granted(Permission::Notifications));
    assert_eq!(host.pictures_directory(), None);
    assert_eq!(host.app_links_unverified(), None);
    assert!(!host.may_install_packages());
}

#[test]
fn errors_state_what_went_wrong() {
    assert_eq!(
        Error::Unsupported.to_string(),
        "the host does not support this effect"
    );
    assert_eq!(
        Error::NoHandler.to_string(),
        "no application can handle this effect"
    );
    assert_eq!(
        Error::Denied.to_string(),
        "the user has not allowed this effect"
    );
    assert_eq!(
        Error::Failed.to_string(),
        "the platform could not perform this effect"
    );
}
