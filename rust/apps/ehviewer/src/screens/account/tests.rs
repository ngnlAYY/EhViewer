use std::sync::Arc;

use ehviewer_preferences::preferences::Value;
use ehviewer_screens::env::{Account, Env};
use tokio::runtime::Runtime;
use url::Url;

use crate::services::testing::{Reply, Server, routes};
use crate::services::{Desktop, Host, Services};

const SIGN_IN_SUCCESS: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/auth/sign_in_success.html");
const SIGN_IN_ERROR: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/auth/sign_in_error.html");
const PROFILE: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/auth/profile.html");
const PROFILE_URL: &str = include_str!("../../../../../test_data/profile_url.html");
const NEWS: &str = include_str!("../../../../../crates/ehviewer-net/test_data/news.html");
const USER_CONFIG: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/user_config.html");

const IDENTITY: [&str; 2] = [
    "ipb_member_id=1; Domain=.e-hentai.org; Path=/",
    "ipb_pass_hash=2; Domain=.e-hentai.org; Path=/",
];

struct Rig {
    _runtime: Runtime,
    services: Arc<Services>,
    desktop: Desktop,
    _server: Server,
    _root: tempfile::TempDir,
}

/// Services over a site whose sign-in accepts every password when `accepting`, and none otherwise.
fn rig(accepting: bool) -> Rig {
    let runtime = Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(move |request| {
        match request.target.as_str() {
            "/index.php?act=Login&CODE=01" if accepting => {
                let mut reply = Reply::ok(SIGN_IN_SUCCESS);
                for header in IDENTITY {
                    reply = reply.with("Set-Cookie", header);
                }
                reply
            }
            "/index.php?act=Login&CODE=01" => Reply::ok(SIGN_IN_ERROR),
            "/" => Reply::ok(PROFILE_URL),
            "/index.php?showuser=6" => Reply::ok(PROFILE),
            "/news.php" => Reply::ok(NEWS),
            "/uconfig.php" => Reply::ok(USER_CONFIG),
            _ => Reply::status(404, ""),
        }
    }));
    let root = tempfile::tempdir().unwrap();
    let desktop = Desktop::new(root.path()).with_routes(routes(&server.origin()));
    let services = Services::start(&desktop).unwrap();
    services.wait_for_background();
    Rig {
        _runtime: runtime,
        services: Arc::new(services),
        desktop,
        _server: server,
        _root: root,
    }
}

impl Rig {
    fn account(&self) -> Arc<dyn Account> {
        self.services.account()
    }

    fn stored(&self, key: &str) -> Option<Value> {
        self.services
            .settings
            .with(Clone::clone)
            .unwrap()
            .get(key)
            .cloned()
    }

    /// Stores a session flag of another type, which no session change can read.
    fn break_session(&self) {
        self.services
            .settings
            .change(|preferences| preferences.set("need_sign_in".to_owned(), Value::Integer(1)))
            .unwrap();
    }
}

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

#[test]
fn a_password_sign_in_commits_the_account_the_site_reports() {
    let rig = rig(true);

    let committed = rig.services.handle().block_on(
        rig.account()
            .sign_in("reader".to_owned(), "secret".to_owned()),
    );

    assert_eq!(committed, Ok(true));
    assert_eq!(rig.stored("has_signed_in"), Some(Value::Boolean(true)));
    assert_eq!(rig.stored("need_sign_in"), Some(Value::Boolean(false)));
    let profile = ehviewer_net::auth::profile::parse(PROFILE).unwrap();
    assert_eq!(
        rig.stored("display_name"),
        Some(text(&profile.display_name))
    );
    assert_eq!(rig.stored("fav_cat_0"), Some(text("Favorites 0")));
}

#[test]
fn rejected_credentials_are_the_sites_message_and_leave_the_account_signed_out() {
    let rig = rig(false);

    let failed = rig.services.handle().block_on(
        rig.account()
            .sign_in("reader".to_owned(), "wrong".to_owned()),
    );

    let failure = failed.unwrap_err();
    assert_ne!(failure.message(), "");
    assert!(!failure.message().contains("wrong"));
    assert_eq!(rig.stored("has_signed_in"), Some(Value::Boolean(false)));
    assert_eq!(rig.stored("need_sign_in"), Some(Value::Boolean(true)));
}

#[test]
fn guest_mode_selects_anonymous_browsing() {
    let rig = rig(true);

    let entered = rig.services.handle().block_on(rig.account().enter_guest());

    assert_eq!(entered, Ok(()));
    assert_eq!(rig.stored("has_signed_in"), Some(Value::Boolean(false)));
    assert_eq!(rig.stored("need_sign_in"), Some(Value::Boolean(false)));
}

#[test]
fn the_webview_sign_in_completes_with_the_cookies_the_page_left() {
    let rig = rig(true);
    let handle = rig.services.handle();
    let handoff = handle.block_on(rig.account().begin_web_sign_in()).unwrap();
    let site = Url::parse("https://e-hentai.org/").unwrap();
    for header in IDENTITY {
        rig.desktop.cookies().store(&site, header);
    }

    let committed = handle.block_on(handoff.complete());

    assert_eq!(committed, Ok(true));
    assert_eq!(rig.stored("has_signed_in"), Some(Value::Boolean(true)));
    let profile = ehviewer_net::auth::profile::parse(PROFILE).unwrap();
    assert_eq!(
        rig.stored("display_name"),
        Some(text(&profile.display_name))
    );
}

#[test]
fn a_newer_session_change_supersedes_the_webview_sign_in() {
    let rig = rig(true);
    let handle = rig.services.handle();
    let handoff = handle.block_on(rig.account().begin_web_sign_in()).unwrap();
    handle.block_on(rig.account().enter_guest()).unwrap();

    assert_eq!(handle.block_on(handoff.complete()), Ok(false));
    assert_eq!(rig.stored("has_signed_in"), Some(Value::Boolean(false)));
}

#[test]
fn an_unreadable_session_fails_both_ways_in_without_a_request() {
    let rig = rig(true);
    rig.break_session();
    let handle = rig.services.handle();

    assert!(
        handle
            .block_on(
                rig.account()
                    .sign_in("reader".to_owned(), "secret".to_owned())
            )
            .is_err()
    );
    assert!(handle.block_on(rig.account().begin_web_sign_in()).is_err());
    assert!(handle.block_on(rig.account().enter_guest()).is_err());
}

#[test]
fn the_desktop_site_setting_is_written_off() {
    let rig = rig(true);
    assert_eq!(rig.stored("desktop_site"), None);

    rig.account().disable_desktop_site().unwrap();

    assert_eq!(rig.stored("desktop_site"), Some(Value::Boolean(false)));
}
