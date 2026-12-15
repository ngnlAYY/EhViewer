use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::shared::SharedPreferences;

use super::{Identity, restore};
use crate::services::Error;

struct Cookies {
    signed_in: AtomicBool,
    removals: Mutex<u32>,
}

impl Cookies {
    fn new(signed_in: bool) -> Self {
        Self {
            signed_in: AtomicBool::new(signed_in),
            removals: Mutex::new(0),
        }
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
}

fn settings(entries: &[(&str, Value)]) -> (tempfile::TempDir, SharedPreferences) {
    let directory = tempfile::tempdir().unwrap();
    let shared = SharedPreferences::new(directory.path().join("settings.preferences_pb"));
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
    shared.read().unwrap()
}

fn block_on<T>(future: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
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
        Err(Error::Setting("need_sign_in"))
    ));
}

#[test]
fn an_unreadable_settings_file_is_a_settings_error() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.preferences_pb");
    std::fs::write(&path, [0xff_u8; 8]).unwrap();
    assert!(matches!(
        block_on(restore(&SharedPreferences::new(path), &Cookies::new(false))),
        Err(Error::Settings(_))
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
