use ehviewer_net::exchange::{Exchange, Field};
use ehviewer_net::gallery::GallerySite;

use super::*;

fn names(prepared: &Prepared) -> Vec<&str> {
    prepared.headers.pairs().map(|(name, _)| name).collect()
}

#[test]
fn a_get_has_the_planned_headers_and_no_body() {
    let plan = Exchange::News.plan(GallerySite::Public);
    let prepared = prepare(&plan, None, "141.0.1", false).unwrap();
    assert_eq!(prepared.method, Method::Get);
    assert_eq!(prepared.form, None);
    assert_eq!(
        names(&prepared),
        ["Referer", "Accept", "Accept-Language", "User-Agent"]
    );
}

#[test]
fn the_desktop_setting_selects_the_user_agent() {
    let plan = Exchange::Home.plan(GallerySite::Public);
    let agent = |desktop| {
        let prepared = prepare(&plan, None, "141.0.1", desktop).unwrap();
        prepared.headers.values("User-Agent").unwrap()[0].clone()
    };
    assert!(agent(false).contains("Android 10"));
    assert!(agent(true).contains("X11; Linux x86_64"));
}

#[test]
fn the_sign_in_form_takes_the_credentials_encoded() {
    let plan = Exchange::SignIn.plan(GallerySite::Public);
    let credentials = Credentials::new("a b&c", "p=é~");
    let prepared = prepare(&plan, Some(&credentials), "1", false).unwrap();
    assert_eq!(prepared.method, Method::Post);
    assert_eq!(
        names(&prepared),
        [
            "Referer",
            "Origin",
            "Accept",
            "Accept-Language",
            "User-Agent"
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
        prepare(&plan, None, "1", false),
        Err(Error::MissingCredentials)
    ));
    plan.form.retain(|field: &Field| field.name != "UserName");
    assert!(matches!(
        prepare(&plan, None, "1", false),
        Err(Error::MissingCredentials)
    ));
    plan.form.retain(|field| field.name != "PassWord");
    assert!(prepare(&plan, None, "1", false).is_ok());
}
