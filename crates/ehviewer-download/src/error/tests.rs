use std::error::Error as _;
use std::io;

use ehviewer_domain::download::DownloadQueueError;

use super::Error;
use crate::archive;

#[test]
fn every_error_has_a_message_and_the_wrapped_ones_a_source() {
    let errors = [
        Error::from(ehviewer_storage::query::Error::Corrupt),
        Error::from(DownloadQueueError::DuplicateEntry(1)),
        Error::from(ehviewer_spider::Error::NoPages),
        Error::from(ehviewer_preferences::store::Error::Io(
            io::ErrorKind::NotFound,
        )),
        Error::Setting("key".to_owned()),
        Error::from(io::Error::other("disk")),
        Error::from(archive::Error::TooManyFiles),
        Error::UnknownLabel("secret".to_owned()),
        Error::from(ehviewer_domain::InvalidInput),
    ];
    let messages: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert!(messages.iter().all(|message| !message.is_empty()));
    assert!(!messages.iter().any(|message| message.contains("secret")));
    let sources = errors
        .iter()
        .filter(|error| error.source().is_some())
        .count();
    assert_eq!(sources, 6);
}
