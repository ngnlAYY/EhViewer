use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::request::{GalleryRequest, build};
use serde_json::json;

use super::*;

#[test]
fn a_get_follows_redirects_once() {
    let plan = get("https://e-hentai.org/x", Some("https://e-hentai.org"));
    assert_eq!(plan.method, Method::Get);
    assert_eq!(plan.referer.as_deref(), Some("https://e-hentai.org"));
    assert!(plan.origin.is_none() && plan.form.is_empty());
    assert!(plan.follow_redirects);
    assert_eq!(plan.attempts, 1);
}

#[test]
fn a_form_post_keeps_the_field_order() {
    let form = vec![
        FormField {
            name: "b".into(),
            value: "2".into(),
        },
        FormField {
            name: "a".into(),
            value: "1".into(),
        },
    ];
    let plan = form_post("https://x.test/p", None, Some("https://x.test"), form);
    assert_eq!(plan.method, Method::Post);
    assert_eq!(plan.origin.as_deref(), Some("https://x.test"));
    let names: Vec<_> = plan.form.iter().map(|field| field.name.as_str()).collect();
    assert_eq!(names, ["b", "a"]);
    assert_eq!(plan.form[0].value, FieldValue::Text("2".to_owned()));
}

#[test]
fn an_api_plan_keeps_its_members_in_document_order() {
    let plan = build(
        GallerySite::Public,
        &GalleryRequest::VoteTag {
            gid: 3,
            token: "t".into(),
            tags: "a:b".into(),
            vote: -1,
        },
    );
    let request = api(plan);
    assert_eq!(request.url, "https://api.e-hentai.org/api.php");
    assert_eq!(request.origin.as_deref(), Some("https://e-hentai.org"));
    assert!(request.signed);
    let names: Vec<_> = request
        .members
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["method", "gid", "token", "tags", "vote"]);
    assert_eq!(request.members[4].1, json!(-1));
}

#[test]
fn members_are_an_object_only() {
    let error = serde_json::from_str::<Members>("[1]").err().unwrap();
    assert!(error.to_string().contains("a JSON object"), "{error}");
}
