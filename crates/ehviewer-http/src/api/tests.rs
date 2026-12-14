use serde_json::json;

use super::*;

fn request(signed: bool) -> ApiRequest {
    ApiRequest {
        url: "https://api.test/api.php".to_owned(),
        referer: Some("https://referer.test/".to_owned()),
        origin: Some("https://origin.test".to_owned()),
        members: vec![
            ("method".to_owned(), json!("rategallery")),
            ("gid".to_owned(), json!(7)),
            ("note".to_owned(), json!("a \"quoted\" \u{e9}")),
            ("absent".to_owned(), Value::Null),
        ],
        signed,
    }
}

fn text(request: &ApiRequest, key: Option<&ApiKey>) -> String {
    String::from_utf8(request.body(key).unwrap()).unwrap()
}

#[test]
fn an_unsigned_body_keeps_the_member_order() {
    assert_eq!(
        text(&request(false), None),
        r#"{"method":"rategallery","gid":7,"note":"a \"quoted\" é","absent":null}"#
    );
}

#[test]
fn a_signed_body_carries_the_key_right_after_the_method() {
    let key = ApiKey::new(-5, "k\"1");
    assert_eq!(
        text(&request(true), Some(&key)),
        r#"{"method":"rategallery","apiuid":-5,"apikey":"k\"1","gid":7,"note":"a \"quoted\" é","absent":null}"#
    );
}

#[test]
fn a_signed_request_without_a_key_is_refused() {
    assert!(matches!(
        request(true).body(None),
        Err(Error::MissingCredentials)
    ));
}

#[test]
fn an_unsigned_request_ignores_a_key() {
    let key = ApiKey::new(1, "k");
    assert!(!text(&request(false), Some(&key)).contains("apiuid"));
}

#[test]
fn the_plan_posts_and_follows_redirects() {
    let plan = request(false).plan();
    assert_eq!(plan.method, Method::Post);
    assert_eq!(plan.url, "https://api.test/api.php");
    assert_eq!(plan.referer.as_deref(), Some("https://referer.test/"));
    assert_eq!(plan.origin.as_deref(), Some("https://origin.test"));
    assert!(plan.form.is_empty() && plan.follow_redirects);
    assert_eq!(plan.attempts, 1);
}

#[test]
fn the_key_prints_nothing() {
    let printed = format!("{:?}", ApiKey::new(123_456, "secret-key"));
    assert!(!printed.contains("123456") && !printed.contains("secret-key"));
}
