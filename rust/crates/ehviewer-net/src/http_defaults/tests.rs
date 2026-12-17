use super::{
    ACCEPT, ACCEPT_LANGUAGE, CLIENT_TIMEOUTS, HeaderEdit, HeaderOp, TRANSFER_TIMEOUTS, Timeouts,
    chrome_major, request_edits, user_agent,
};

const CHROME: &str = "131.0.6778.135";
const MOBILE: &str = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";
const DESKTOP: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

fn edit(op: HeaderOp, name: &str, values: &[&str]) -> HeaderEdit {
    HeaderEdit {
        op,
        name: name.to_owned(),
        values: values.iter().map(|&value| value.to_owned()).collect(),
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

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
fn requests_get_accept_language_and_the_user_agent() {
    assert_eq!(
        request_edits(CHROME, false, false, None),
        vec![
            edit(HeaderOp::Append, "Accept", &[ACCEPT]),
            edit(HeaderOp::Append, "Accept-Language", &[ACCEPT_LANGUAGE]),
            edit(HeaderOp::Set, "User-Agent", &[MOBILE]),
        ]
    );
    assert_eq!(
        request_edits(CHROME, true, true, None),
        vec![
            edit(HeaderOp::Append, "Accept-Language", &[ACCEPT_LANGUAGE]),
            edit(HeaderOp::Set, "User-Agent", &[DESKTOP]),
        ]
    );
}

#[test]
fn a_requests_own_accept_language_comes_first_and_moves_to_the_end() {
    assert_eq!(
        request_edits(CHROME, false, true, Some(&strings(&["fr", "fr"]))),
        vec![
            edit(
                HeaderOp::Replace,
                "Accept-Language",
                &["fr", "fr", ACCEPT_LANGUAGE]
            ),
            edit(HeaderOp::Set, "User-Agent", &[MOBILE]),
        ]
    );
    assert_eq!(
        request_edits(
            CHROME,
            false,
            true,
            Some(&strings(&[ACCEPT_LANGUAGE, "fr"]))
        )[0],
        edit(
            HeaderOp::Replace,
            "Accept-Language",
            &[ACCEPT_LANGUAGE, "fr"]
        )
    );
    assert_eq!(
        request_edits(CHROME, false, true, Some(&[]))[0],
        edit(HeaderOp::Replace, "Accept-Language", &[ACCEPT_LANGUAGE])
    );
}

#[test]
fn timeouts_bound_the_exchange_but_not_a_transfer() {
    assert_eq!(
        CLIENT_TIMEOUTS,
        Timeouts {
            request_millis: Some(10_000),
            ..Timeouts::default()
        }
    );
    assert_eq!(TRANSFER_TIMEOUTS, Timeouts::default());
}
