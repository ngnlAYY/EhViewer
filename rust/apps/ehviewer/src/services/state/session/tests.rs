use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::shared::SharedPreferences;

use ehviewer_data::Error;
use ehviewer_data::session::{Profile, SessionAuthentication, SessionController, SessionStore};
use ehviewer_domain::session::GallerySite;

use super::{Identity, Store};

struct Cookies {
    signed_in: AtomicBool,
    removals: Mutex<u32>,
    flushes: Mutex<u32>,
}

impl Cookies {
    fn new(signed_in: bool) -> Arc<Self> {
        Arc::new(Self {
            signed_in: AtomicBool::new(signed_in),
            removals: Mutex::new(0),
            flushes: Mutex::new(0),
        })
    }

    fn removals(&self) -> u32 {
        *self.removals.lock().unwrap()
    }
}

impl Identity for Cookies {
    fn has_signed_in(&self) -> bool {
        self.signed_in.load(Ordering::SeqCst)
    }

    fn remove_all_cookies(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {
            *self.removals.lock().unwrap() += 1;
            self.signed_in.store(false, Ordering::SeqCst);
        })
    }

    fn flush(&self) {
        *self.flushes.lock().unwrap() += 1;
    }
}

fn controller(shared: &SharedPreferences, cookies: &Arc<Cookies>) -> SessionController {
    SessionController::new(Arc::new(Store::new(
        shared.clone(),
        Arc::clone(cookies) as Arc<dyn Identity>,
    )))
}

async fn restore(shared: &SharedPreferences, cookies: &Arc<Cookies>) -> Result<(), Error> {
    controller(shared, cookies).restore().await
}

fn settings(entries: &[(&str, Value)]) -> (tempfile::TempDir, SharedPreferences) {
    let directory = tempfile::tempdir().unwrap();
    let shared = SharedPreferences::deferred(directory.path().join("settings.preferences_pb"));
    shared
        .change(|preferences| {
            for (key, value) in entries {
                preferences.set((*key).to_owned(), value.clone());
            }
        })
        .unwrap();
    (directory, shared)
}

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

fn read(shared: &SharedPreferences) -> Preferences {
    shared.with(Clone::clone).unwrap()
}

fn block_on<T>(future: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

#[test]
fn the_cookie_check_needs_no_readable_settings() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.preferences_pb");
    std::fs::write(&path, [0xff, 0xff, 0xff]).unwrap();
    let store = Store::new(SharedPreferences::deferred(path), Cookies::new(true));

    assert!(store.has_auth_cookies());
    assert!(store.snapshot().is_err());
}

#[test]
fn a_first_start_without_cookies_is_a_signed_out_account_that_must_choose() {
    let (_directory, shared) = settings(&[]);
    let cookies = Cookies::new(false);

    block_on(restore(&shared, &cookies)).unwrap();

    let stored = read(&shared);
    assert_eq!(stored.get("has_signed_in"), Some(&Value::Boolean(false)));
    assert_eq!(stored.get("need_sign_in"), Some(&Value::Boolean(true)));
    assert_eq!(stored.get("gallery_site_2"), Some(&Value::Integer(0)));
    assert_eq!(cookies.removals(), 0);
}

#[test]
fn a_signed_in_account_with_its_cookies_keeps_its_profile_and_site() {
    let (_directory, shared) = settings(&[
        ("has_signed_in", Value::Boolean(true)),
        ("need_sign_in", Value::Boolean(false)),
        ("display_name", text("reader")),
        ("avatar", text("https://example.invalid/avatar.png")),
        ("gallery_site_2", Value::Integer(1)),
    ]);
    let cookies = Cookies::new(true);

    block_on(restore(&shared, &cookies)).unwrap();

    let stored = read(&shared);
    assert_eq!(stored.get("has_signed_in"), Some(&Value::Boolean(true)));
    assert_eq!(stored.get("need_sign_in"), Some(&Value::Boolean(false)));
    assert_eq!(stored.get("display_name"), Some(&text("reader")));
    assert_eq!(stored.get("gallery_site_2"), Some(&Value::Integer(1)));
    assert_eq!(cookies.removals(), 0);
}

#[test]
fn cookies_without_a_stored_choice_are_a_signed_in_account_only_when_no_sign_in_is_required() {
    let (_directory, shared) = settings(&[("need_sign_in", Value::Boolean(false))]);
    let cookies = Cookies::new(true);

    block_on(restore(&shared, &cookies)).unwrap();

    assert_eq!(
        read(&shared).get("has_signed_in"),
        Some(&Value::Boolean(true))
    );
}

#[test]
fn a_signed_in_account_that_lost_its_cookies_must_sign_in_again() {
    let (_directory, shared) = settings(&[
        ("has_signed_in", Value::Boolean(true)),
        ("need_sign_in", Value::Boolean(false)),
        ("display_name", text("reader")),
        ("avatar", text("avatar")),
        ("gallery_site_2", Value::Integer(1)),
    ]);
    let cookies = Cookies::new(false);

    block_on(restore(&shared, &cookies)).unwrap();

    let stored = read(&shared);
    assert_eq!(stored.get("has_signed_in"), Some(&Value::Boolean(false)));
    assert_eq!(stored.get("need_sign_in"), Some(&Value::Boolean(true)));
    assert_eq!(stored.get("display_name"), None);
    assert_eq!(stored.get("avatar"), None);
    assert_eq!(stored.get("gallery_site_2"), Some(&Value::Integer(0)));
    assert_eq!(cookies.removals(), 0);
}

#[test]
fn a_required_sign_in_removes_the_cookies_that_remain() {
    let (_directory, shared) = settings(&[
        ("has_signed_in", Value::Boolean(true)),
        ("need_sign_in", Value::Boolean(true)),
    ]);
    let cookies = Cookies::new(true);

    block_on(restore(&shared, &cookies)).unwrap();

    assert_eq!(cookies.removals(), 1);
    assert!(!cookies.has_signed_in());
    assert_eq!(
        read(&shared).get("has_signed_in"),
        Some(&Value::Boolean(false))
    );
}

#[test]
fn a_guest_keeps_no_cookies() {
    let (_directory, shared) = settings(&[
        ("has_signed_in", Value::Boolean(false)),
        ("need_sign_in", Value::Boolean(false)),
    ]);
    let cookies = Cookies::new(true);

    block_on(restore(&shared, &cookies)).unwrap();

    let stored = read(&shared);
    assert_eq!(cookies.removals(), 1);
    assert_eq!(stored.get("has_signed_in"), Some(&Value::Boolean(false)));
    assert_eq!(stored.get("need_sign_in"), Some(&Value::Boolean(false)));
}

#[test]
fn a_flag_of_another_type_names_its_key() {
    let (_directory, shared) = settings(&[("need_sign_in", Value::Integer(1))]);
    assert!(matches!(
        block_on(restore(&shared, &Cookies::new(false))),
        Err(Error::SettingType(key)) if key == "need_sign_in"
    ));
}

#[test]
fn an_unreadable_settings_file_is_a_settings_error() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.preferences_pb");
    std::fs::write(&path, [0xff_u8; 8]).unwrap();
    assert!(matches!(
        block_on(restore(
            &SharedPreferences::deferred(path),
            &Cookies::new(false)
        )),
        Err(Error::Preferences(_))
    ));
}

#[test]
fn the_multi_page_viewer_follows_the_hath_perks_of_the_jar() {
    use ehviewer_http::CookieJar as _;

    let jar = ehviewer_http::MemoryJar::new();
    let site = url::Url::parse("https://e-hentai.org").unwrap();
    assert!(!super::mpv_available(&jar));
    jar.store(&site, "hath_perks=m1.q-a5; Domain=e-hentai.org; Path=/");
    assert!(super::mpv_available(&jar));
}

#[test]
fn a_sign_in_stores_the_name_the_avatar_the_site_and_the_flags() {
    let (_directory, shared) = settings(&[
        ("need_sign_in", Value::Boolean(true)),
        ("avatar", text("stale-avatar")),
    ]);
    let cookies = Cookies::new(false);
    let controller = controller(&shared, &cookies);

    let committed = block_on(async {
        let attempt = controller.begin_sign_in().await.unwrap();
        cookies.signed_in.store(true, Ordering::SeqCst);
        controller
            .finish_sign_in(attempt, async {
                SessionAuthentication {
                    username: Some("reader".to_owned()),
                    profile: Some(Profile {
                        display_name: "reader".to_owned(),
                        avatar: Some("https://example.invalid/a.png".to_owned()),
                    }),
                    site: GallerySite::ExHentai,
                }
            })
            .await
            .unwrap()
    });

    assert!(committed);
    let stored = read(&shared);
    assert_eq!(stored.get("has_signed_in"), Some(&Value::Boolean(true)));
    assert_eq!(stored.get("need_sign_in"), Some(&Value::Boolean(false)));
    assert_eq!(stored.get("display_name"), Some(&text("reader")));
    assert_eq!(
        stored.get("avatar"),
        Some(&text("https://example.invalid/a.png"))
    );
    assert_eq!(stored.get("gallery_site_2"), Some(&Value::Integer(1)));
}

#[test]
fn a_profile_without_an_avatar_removes_the_stored_avatar() {
    let (_directory, shared) = settings(&[
        ("has_signed_in", Value::Boolean(true)),
        ("need_sign_in", Value::Boolean(false)),
        ("display_name", text("old")),
        ("avatar", text("old-avatar")),
    ]);
    let cookies = Cookies::new(true);
    let controller = controller(&shared, &cookies);

    let refreshed = block_on(controller.refresh_profile(|| async {
        Ok(Profile {
            display_name: "new".to_owned(),
            avatar: None,
        })
    }));

    assert!(refreshed.unwrap());
    let stored = read(&shared);
    assert_eq!(stored.get("display_name"), Some(&text("new")));
    assert_eq!(stored.get("avatar"), None);
}

#[test]
fn the_cookie_flush_reaches_the_platform() {
    let (_directory, shared) = settings(&[]);
    let cookies = Cookies::new(true);
    ehviewer_data::session::SessionStore::flush_cookies(&Store::new(
        shared,
        Arc::clone(&cookies) as Arc<dyn Identity>,
    ));
    assert_eq!(*cookies.flushes.lock().unwrap(), 1);
}
