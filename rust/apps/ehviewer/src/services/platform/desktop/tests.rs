use super::Desktop;
use crate::services::Host;
use crate::services::Target;
use crate::services::layout::APPLICATION_ID;

#[test]
fn every_call_returns_the_same_cookie_store() {
    let desktop = Desktop::new("/data/app");
    assert!(std::sync::Arc::ptr_eq(
        &desktop.cookies(),
        &desktop.cookies()
    ));
}

#[test]
fn a_directory_target_is_created_and_a_tree_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let desktop = Desktop::new(root.path());
    let path = root.path().join("downloads");
    let location = desktop
        .download_location(&Target::Directory(path.clone()))
        .unwrap();
    assert!(path.is_dir());
    assert!(location.directory("1-gallery", false).unwrap().is_none());
    let refused = desktop
        .download_location(&Target::Tree("content://tree".to_owned()))
        .err()
        .unwrap();
    assert_eq!(refused.kind(), std::io::ErrorKind::Unsupported);
}

#[test]
fn the_identity_is_the_account_of_the_cookie_store() {
    let desktop = Desktop::new("/data/app");
    let identity = desktop.identity();
    assert!(!identity.has_signed_in());

    let site: url::Url = "https://e-hentai.org/".parse().unwrap();
    for header in [
        "ipb_member_id=1; Domain=.e-hentai.org",
        "ipb_pass_hash=2; Domain=.e-hentai.org",
    ] {
        desktop.cookies().store(&site, header);
    }
    assert!(identity.has_signed_in());

    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(identity.remove_all_cookies());
    identity.flush();
    assert!(!identity.has_signed_in());
    assert_eq!(desktop.cookies().stored(&site), None);
}

#[test]
fn routes_and_the_time_zone_belong_to_the_platform() {
    let desktop = Desktop::new("/data/app").with_routes(vec![ehviewer_http::Route {
        host: "e-hentai.org".to_owned(),
        origin: "http://127.0.0.1:1".to_owned(),
    }]);
    assert_eq!(desktop.environment().routes.len(), 1);
    assert_eq!(desktop.environment().package.name, APPLICATION_ID);
    assert!(desktop.environment().device_info.starts_with("OS="));
    assert_eq!(desktop.zone().offset_seconds(0), 0);
    assert!(desktop.platform_decoder().is_none());
}
