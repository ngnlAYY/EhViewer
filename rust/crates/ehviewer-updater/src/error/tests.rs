use super::*;

#[test]
fn every_error_has_a_fixed_text_without_values() {
    let errors = [
        Error::Http(ehviewer_http::Error::Timeout),
        Error::Status(503),
        Error::Response(ehviewer_net::Error::Invalid(
            "Invalid update response".into(),
        )),
        Error::Policy(update_policy::Error::EmptyRelease),
        Error::Preferences(ehviewer_preferences::store::Error::Io(
            io::ErrorKind::NotFound,
        )),
        Error::SettingType("last_update_time"),
        Error::Package(UpdatePackageError::Missing),
        Error::Io(io::ErrorKind::NotFound),
        Error::TooLarge,
        Error::Empty,
        Error::ConnectTimeout,
        Error::LowSpeed,
        Error::WrongPackage,
        Error::PermissionDenied,
    ];
    for error in &errors {
        assert!(!error.to_string().is_empty(), "{error:?}");
    }
    assert_eq!(errors[1].to_string(), "The update server answered 503");
    assert_eq!(
        errors[5].to_string(),
        "setting last_update_time holds a value of another type"
    );
}

#[test]
fn the_sources_convert() {
    assert!(matches!(
        Error::from(ehviewer_preferences::store::Error::Io(
            io::ErrorKind::NotFound
        )),
        Error::Preferences(_)
    ));
    assert!(matches!(
        Error::from(io::Error::from(io::ErrorKind::NotFound)),
        Error::Io(io::ErrorKind::NotFound)
    ));
    assert!(matches!(
        Error::from(UpdatePackageError::Limit),
        Error::Package(_)
    ));
    assert!(matches!(
        Error::from(update_policy::Error::InvalidClock),
        Error::Policy(_)
    ));
    assert!(matches!(
        Error::from(ehviewer_http::Error::Timeout),
        Error::Http(_)
    ));
    assert!(matches!(
        Error::from(ehviewer_net::Error::Invalid("x".into())),
        Error::Response(_)
    ));
}
