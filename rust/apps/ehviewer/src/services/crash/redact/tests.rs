use super::redact;

#[test]
fn cookie_values_are_removed_wherever_they_appear() {
    assert_eq!(
        redact("sent ipb_member_id=123; ipb_pass_hash=abcdef; igneous=xyz done"),
        "sent ipb_member_id=[redacted]; ipb_pass_hash=[redacted]; igneous=[redacted] done"
    );
}

#[test]
fn form_fields_and_debug_output_are_removed() {
    assert_eq!(
        redact("UserName=alice&PassWord=hunter2&b=d"),
        "UserName=[redacted]&PassWord=[redacted]&b=d"
    );
    assert_eq!(
        redact(r#"Credentials { "password": "hunter2", "other": 1 }"#),
        r#"Credentials { "password": "[redacted]", "other": 1 }"#
    );
    assert_eq!(
        redact("password: hunter2 rest"),
        "password: [redacted] rest"
    );
}

#[test]
fn a_cookie_header_is_removed_to_the_end_of_its_line() {
    assert_eq!(
        redact("Cookie: a=1; b=2\nnext line"),
        "Cookie: [redacted]\nnext line"
    );
    assert_eq!(
        redact("set-cookie:ipb_pass_hash=1; Path=/"),
        "set-cookie:[redacted]"
    );
}

#[test]
fn text_without_credentials_is_unchanged() {
    for text in [
        "",
        "plain message",
        "skip the ask: sketch",
        "passwords are fine",
        "a ünïcode message",
        "my_password_hint=none is not a secret name",
    ] {
        assert_eq!(redact(text), text);
    }
}

#[test]
fn a_name_that_ends_the_text_has_no_value_to_remove() {
    assert_eq!(redact("cookie"), "cookie");
    assert_eq!(redact("password="), "password=[redacted]");
}

#[test]
fn a_name_inside_another_word_is_not_a_credential() {
    assert_eq!(redact("task=1"), "task=1");
    assert_eq!(redact("ask:me"), "ask:me");
}
