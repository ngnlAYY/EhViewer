use super::*;

#[test]
fn defaults_are_the_application_values() {
    let config = Config::new("141.0.7390.122");
    assert_eq!(config.chrome_version, "141.0.7390.122");
    assert!(!config.desktop_site);
    assert_eq!(config.timeouts, CLIENT_TIMEOUTS);
    assert_eq!(config.transfer_timeouts, TRANSFER_TIMEOUTS);
    assert_eq!(config.body_limit, 524_288);
    assert_eq!(config.extra_roots, Vec::<Vec<u8>>::new());
    assert_eq!(config.routes, Vec::<Route>::new());
}
