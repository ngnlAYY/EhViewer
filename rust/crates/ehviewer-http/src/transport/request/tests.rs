use ehviewer_net::exchange::{Exchange, Field};
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::http_defaults::user_agent;

use super::*;

fn agent(desktop: bool) -> HeaderValue {
    HeaderValue::from_str(&user_agent("141.0.1", desktop)).unwrap()
}

fn prepared(plan: &Plan, credentials: Option<&Credentials>) -> Result<Prepared, Error> {
    prepare(plan, credentials, Some(&agent(false)))
}

fn names(prepared: &Prepared) -> Vec<&str> {
    prepared.headers.keys().map(HeaderName::as_str).collect()
}

#[test]
fn a_get_has_the_planned_headers_and_no_body() {
    let plan = Exchange::News.plan(GallerySite::Public);
    let prepared = prepared(&plan, None).unwrap();
    assert_eq!(prepared.method, Method::Get);
    assert_eq!(prepared.form, None);
    assert_eq!(
        names(&prepared),
        ["referer", "accept", "accept-language", "user-agent"]
    );
    assert_eq!(prepared.headers[header::USER_AGENT], agent(false));
}

#[test]
fn a_planned_accept_replaces_the_default() {
    let mut plan = Plan::get("https://site.test/", None);
    plan.accept = Some("application/json".to_owned());
    let prepared = prepared(&plan, None).unwrap();
    assert_eq!(
        names(&prepared),
        ["accept", "accept-language", "user-agent"]
    );
    assert_eq!(prepared.headers[header::ACCEPT], "application/json");
}

#[test]
fn a_value_that_cannot_be_sent_is_refused() {
    let plan = Plan::get("https://site.test/", Some("a\nb"));
    assert!(matches!(prepared(&plan, None), Err(Error::InvalidHeader)));
    let plan = Plan::get("https://site.test/", None);
    assert!(matches!(
        prepare(&plan, None, None),
        Err(Error::InvalidHeader)
    ));
}

#[test]
fn the_sign_in_form_takes_the_credentials_encoded() {
    let plan = Exchange::SignIn.plan(GallerySite::Public);
    let credentials = Credentials::new("a b&c", "p=é~");
    let prepared = prepared(&plan, Some(&credentials)).unwrap();
    assert_eq!(prepared.method, Method::Post);
    assert_eq!(
        names(&prepared),
        [
            "referer",
            "origin",
            "accept",
            "accept-language",
            "user-agent"
        ]
    );
    assert_eq!(
        String::from_utf8(prepared.form.unwrap()).unwrap(),
        "referer=https%3A%2F%2Fforums.e-hentai.org%2Findex.php%3Fact%3DLogin%26CODE%3D00\
         &b=&bt=&UserName=a+b%26c&PassWord=p%3D%C3%A9~&CookieDate=1"
    );
}

#[test]
fn credential_fields_without_credentials_fail() {
    let mut plan = Exchange::SignIn.plan(GallerySite::Public);
    assert!(matches!(
        prepared(&plan, None),
        Err(Error::MissingCredentials)
    ));
    plan.form.retain(|field: &Field| field.name != "UserName");
    assert!(matches!(
        prepared(&plan, None),
        Err(Error::MissingCredentials)
    ));
    plan.form.retain(|field| field.name != "PassWord");
    assert!(prepared(&plan, None).is_ok());
}
