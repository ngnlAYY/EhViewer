use ehviewer_net::http_defaults::request_edits;

use super::*;

fn order(headers: &RequestHeaders) -> Vec<(&str, &str)> {
    headers.pairs().collect()
}

#[test]
fn the_default_edits_follow_the_requests_own_headers() {
    let mut headers = RequestHeaders::default();
    headers.append("Referer", "https://r.test/");
    headers.append("Origin", "https://o.test");
    let edits = request_edits(
        "141.0.1",
        false,
        headers.contains("Accept"),
        headers.values("Accept-Language"),
    );
    for edit in &edits {
        headers.apply(edit);
    }
    let names: Vec<_> = order(&headers).into_iter().map(|(name, _)| name).collect();
    assert_eq!(
        names,
        [
            "Referer",
            "Origin",
            "Accept",
            "Accept-Language",
            "User-Agent"
        ]
    );
}

#[test]
fn replace_moves_the_name_to_the_end_with_its_values_first() {
    let mut headers = RequestHeaders::default();
    headers.append("Accept-Language", "de");
    headers.append("Referer", "r");
    for edit in request_edits("1", false, true, headers.values("Accept-Language")) {
        headers.apply(&edit);
    }
    let agent = ehviewer_net::http_defaults::user_agent("1", false);
    assert_eq!(
        order(&headers),
        [
            ("Referer", "r"),
            ("Accept-Language", "de"),
            ("Accept-Language", "en-US,en;q=0.9"),
            ("User-Agent", agent.as_str()),
        ]
    );
}

#[test]
fn set_replaces_in_place_and_appends_when_absent() {
    let mut headers = RequestHeaders::default();
    headers.append("A", "1");
    headers.append("B", "2");
    headers.set("a", Some("9"));
    headers.set("C", Some("3"));
    assert_eq!(order(&headers), [("A", "9"), ("B", "2"), ("C", "3")]);
    headers.set("B", None);
    headers.set("Z", None);
    assert_eq!(order(&headers), [("A", "9"), ("C", "3")]);
}

#[test]
fn append_joins_a_known_name_case_insensitively() {
    let mut headers = RequestHeaders::default();
    headers.append("Accept", "a");
    headers.append("accept", "b");
    assert_eq!(
        headers.values("ACCEPT"),
        Some(&["a".to_owned(), "b".to_owned()][..])
    );
    assert_eq!(headers.values("Other"), None);
    headers.remove("Other");
    headers.remove("Accept");
    assert!(!headers.contains("accept"));
}
