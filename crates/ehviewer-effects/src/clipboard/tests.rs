use super::url_text;

#[test]
fn text_without_a_score_is_read() {
    assert_eq!(
        url_text("https://e-hentai.org/g/1/a/", None).as_deref(),
        Some("https://e-hentai.org/g/1/a/")
    );
}

#[test]
fn empty_text_is_not_read() {
    assert_eq!(url_text("", None), None);
    assert_eq!(url_text("", Some(0.9)), None);
}

#[test]
fn a_score_of_zero_or_less_rules_the_text_out() {
    assert_eq!(url_text("hello", Some(0.0)), None);
    assert_eq!(url_text("hello", Some(-1.0)), None);
    assert_eq!(url_text("hello", Some(0.1)).as_deref(), Some("hello"));
}
