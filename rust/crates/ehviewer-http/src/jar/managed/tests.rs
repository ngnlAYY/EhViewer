use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

/// A manager that keeps the cookies by host, with the names and values of the
/// headers it receives.
#[derive(Default)]
struct Memory {
    cookies: Mutex<Vec<(String, String, String)>>,
    flushed: AtomicUsize,
}

fn host(url: &str) -> String {
    Url::parse(url).unwrap().host_str().unwrap().to_owned()
}

impl CookieManager for Memory {
    fn cookie(&self, url: &str) -> Option<String> {
        let host = host(url);
        let cookies: Vec<_> = self
            .cookies
            .lock()
            .unwrap()
            .iter()
            .filter(|(owner, ..)| *owner == host)
            .map(|(_, name, value)| format!("{name}={value}"))
            .collect();
        (!cookies.is_empty()).then(|| cookies.join("; "))
    }

    fn set_cookie(&self, url: &str, header: &str) {
        let host = host(url);
        let first = header.split(';').next().unwrap();
        let (name, value) = first.split_once('=').unwrap();
        let mut cookies = self.cookies.lock().unwrap();
        cookies.retain(|(owner, key, _)| !(*owner == host && key == name));
        if !header.contains("Max-Age=0") {
            cookies.push((host, name.to_owned(), value.to_owned()));
        }
    }

    fn flush(&self) {
        self.flushed.fetch_add(1, Ordering::SeqCst);
    }

    async fn remove_all_cookies(&self) {
        self.cookies.lock().unwrap().clear();
        self.flush();
    }
}

fn url(text: &str) -> Url {
    text.parse().unwrap()
}

fn signed_in() -> ManagedJar<Memory> {
    let jar = ManagedJar::new(Memory::default());
    jar.save_response(
        &url("https://e-hentai.org/"),
        &[
            "ipb_member_id=1234567".to_owned(),
            "ipb_pass_hash=0123abcd".to_owned(),
            "hath_perks=m2-x".to_owned(),
            "cf_clearance=ok".to_owned(),
        ],
    )
    .unwrap();
    jar.save_response(&url("https://exhentai.org/"), &["igneous=fedc".to_owned()])
        .unwrap();
    jar
}

#[test]
fn the_request_header_is_the_stored_cookies_and_nw_on_the_public_site() {
    let jar = ManagedJar::new(Memory::default());
    assert_eq!(jar.request_header(&url("https://exhentai.org/")), None);
    assert_eq!(
        jar.request_header(&url("https://e-hentai.org/x"))
            .as_deref(),
        Some("nw=1")
    );
    jar.save_response(&url("https://exhentai.org/"), &["igneous=a b".to_owned()])
        .unwrap();
    assert_eq!(
        jar.request_header(&url("https://exhentai.org/")).as_deref(),
        Some("igneous=a+b")
    );
}

#[test]
fn a_response_stores_every_header_in_order_except_the_analytics_cookie() {
    let jar = ManagedJar::new(Memory::default());
    let here = url("http://a.test/");
    jar.save_response(
        &here,
        &[
            "a=1, b=2".to_owned(),
            "__utmp=x".to_owned(),
            "c=3".to_owned(),
        ],
    )
    .unwrap();
    assert_eq!(jar.stored(&here).as_deref(), Some("a=1; b=2; c=3"));
}

#[test]
fn a_header_that_does_not_parse_stores_nothing() {
    let jar = ManagedJar::new(Memory::default());
    let here = url("http://a.test/");
    let error = jar.save_response(&here, &["a=1".to_owned(), "b=1; Max-Age=x".to_owned()]);
    assert!(matches!(error, Err(Error::Cookie(_))));
    assert_eq!(jar.stored(&here), None);
}

#[test]
fn the_site_reads_follow_the_stored_cookies() {
    let jar = signed_in();
    assert!(jar.has_signed_in());
    assert_eq!(jar.user_id().as_deref(), Some("1234567"));
    assert_eq!(jar.hath_perks().as_deref(), Some("m2"));
    assert!(jar.is_cloudflare_bypassed());
    assert_eq!(
        jar.identity_cookies(),
        IdentityCookies {
            member_id: Some("1234567".to_owned()),
            pass_hash: Some("0123abcd".to_owned()),
            igneous: Some("fedc".to_owned()),
        }
    );
}

#[test]
fn an_empty_store_reads_as_signed_out() {
    let jar = ManagedJar::new(Memory::default());
    assert!(!jar.has_signed_in());
    assert_eq!(jar.user_id(), None);
    assert_eq!(jar.hath_perks(), None);
    assert!(!jar.is_cloudflare_bypassed());
    assert_eq!(jar.identity_cookies(), IdentityCookies::default());
}

#[test]
fn clearing_igneous_removes_it_for_the_exhentai_host_only() {
    let jar = signed_in();
    jar.clear_igneous();
    assert_eq!(jar.identity_cookies().igneous, None);
    assert!(jar.has_signed_in());
}

#[test]
fn captured_request_cookies_are_stored_raw_for_the_url() {
    let jar = ManagedJar::new(Memory::default());
    let here = url("https://exhentai.org/");
    jar.capture_request_cookies(&here, "a=1; __utmp=2; b=x y")
        .unwrap();
    assert_eq!(jar.stored(&here).as_deref(), Some("a=1; b=x y"));
}

#[test]
fn a_captured_cookie_that_does_not_render_fails_after_the_cookies_before_it() {
    let jar = ManagedJar::new(Memory::default());
    let here = url("https://exhentai.org/");
    let error = jar.capture_request_cookies(&here, "a=1; \u{1f}b=2");
    assert!(matches!(error, Err(Error::Cookie(_))));
    assert_eq!(jar.stored(&here).as_deref(), Some("a=1"));
}

#[tokio::test]
async fn removing_every_cookie_waits_for_the_manager_and_flush_reaches_it() {
    let jar = signed_in();
    jar.remove_all_cookies().await;
    assert!(!jar.has_signed_in());
    assert_eq!(jar.manager.flushed.load(Ordering::SeqCst), 1);
    jar.flush();
    assert_eq!(jar.manager.flushed.load(Ordering::SeqCst), 2);
}
