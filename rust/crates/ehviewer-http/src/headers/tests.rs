use super::*;

fn headers() -> Headers {
    Headers::from_pairs(vec![
        ("Set-Cookie".to_owned(), "a=1".to_owned()),
        ("location".to_owned(), "/next".to_owned()),
        ("set-cookie".to_owned(), "b=2".to_owned()),
    ])
}

#[test]
fn lookups_ignore_case_and_keep_order() {
    let headers = headers();
    assert_eq!(headers.get("LOCATION"), Some("/next"));
    assert_eq!(headers.get("etag"), None);
    assert_eq!(
        headers.get_all("Set-Cookie").collect::<Vec<_>>(),
        ["a=1", "b=2"]
    );
}

#[test]
fn iteration_yields_every_pair_in_order() {
    let headers = headers();
    let names: Vec<_> = headers.iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["Set-Cookie", "location", "set-cookie"]);
}
