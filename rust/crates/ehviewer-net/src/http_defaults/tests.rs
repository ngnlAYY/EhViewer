use super::{CLIENT_TIMEOUTS, Timeouts, chrome_major, user_agent};

const CHROME: &str = "131.0.6778.135";
const MOBILE: &str = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";
const DESKTOP: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[test]
fn the_major_version_is_the_text_before_the_first_dot() {
    assert_eq!(chrome_major(CHROME), "131");
    assert_eq!(chrome_major("131"), "131");
    assert_eq!(chrome_major(".5"), "");
    assert_eq!(chrome_major(""), "");
}

#[test]
fn user_agents_are_chromes_for_the_major_version() {
    assert_eq!(user_agent(CHROME, false), MOBILE);
    assert_eq!(user_agent(CHROME, true), DESKTOP);
    assert_eq!(
        user_agent("unknown", false),
        "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/unknown.0.0.0 Mobile Safari/537.36"
    );
}

#[test]
fn the_client_bounds_the_whole_exchange_only() {
    assert_eq!(
        CLIENT_TIMEOUTS,
        Timeouts {
            request_millis: Some(10_000),
            ..Timeouts::default()
        }
    );
}
