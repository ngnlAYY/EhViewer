use super::*;
use std::error::Error as _;

#[test]
fn each_error_has_a_text_without_values() {
    let texts = [
        Error::Engine(ehviewer_engine::Error::ParseFailure).to_string(),
        Error::Storage(ehviewer_storage::query::Error::Corrupt).to_string(),
        Error::Preferences(ehviewer_preferences::store::Error::Io(
            std::io::ErrorKind::NotFound,
        ))
        .to_string(),
        Error::SettingType("comment_threshold".to_owned()).to_string(),
        Error::FavoriteCategories.to_string(),
        Error::InvalidInput.to_string(),
        Error::Pattern.to_string(),
        Error::NeedLogin.to_string(),
        Error::Interrupted.to_string(),
    ];
    assert!(texts.iter().all(|text| !text.is_empty()));
    assert!(texts[3].contains("comment_threshold"));
    assert_eq!(
        Error::FavoriteCategories.to_string(),
        "a page of the site does not give ten favorite categories or counts"
    );
    assert_eq!(Error::Interrupted.to_string(), "a task did not finish");
}

#[test]
fn wrapped_errors_are_their_sources() {
    assert!(
        Error::from(ehviewer_engine::Error::ParseFailure)
            .source()
            .is_some()
    );
    assert!(
        Error::from(ehviewer_storage::query::Error::Unwritable)
            .source()
            .is_some()
    );
    assert!(
        Error::from(ehviewer_preferences::store::Error::Io(
            std::io::ErrorKind::Other
        ))
        .source()
        .is_some()
    );
    assert!(Error::InvalidInput.source().is_none());
}
