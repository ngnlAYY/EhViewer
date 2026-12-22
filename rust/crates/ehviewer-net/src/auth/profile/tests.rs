use super::{parse, parse_url};
use crate::Error;

const PROFILE_URL: &str = include_str!("../../../../../test_data/profile_url.html");
const PROFILE: &str = include_str!("../../../test_data/auth/profile.html");
#[test]
fn parses_profile_url_and_reports_missing_login() {
    assert_eq!(
        parse_url(PROFILE_URL).expect("profile URL fixture should parse"),
        "https://forums.e-hentai.org/index.php?showuser=6"
    );
    assert_eq!(
        parse_url("<!doctype html><html><body></body></html>"),
        Err(Error::NeedLogin)
    );
}

#[test]
fn parses_display_name_and_relative_or_absolute_avatar() {
    let relative = parse(PROFILE).expect("profile fixture should parse");
    assert_eq!(relative.display_name, "Reader & Artist");
    assert_eq!(
        relative.avatar.as_deref(),
        Some("https://forums.e-hentai.org/ehgt/avatar.png")
    );

    let absolute = PROFILE.replace("/ehgt/avatar.png", "https://cdn.example/avatar.png");
    assert_eq!(
        parse(&absolute)
            .expect("absolute avatar should parse")
            .avatar
            .as_deref(),
        Some("https://cdn.example/avatar.png")
    );

    let bare_relative = PROFILE.replace("/ehgt/avatar.png", "avatar.png");
    assert_eq!(
        parse(&bare_relative)
            .expect("bare relative avatar should parse")
            .avatar
            .as_deref(),
        Some("https://forums.e-hentai.org/avatar.png")
    );
}

#[test]
fn accepts_missing_avatar_and_rejects_missing_or_empty_name() {
    let without_avatar = PROFILE.replace("<img src=\"/ehgt/avatar.png\">", "");
    assert_eq!(
        parse(&without_avatar).expect("avatar is optional").avatar,
        None
    );
    assert_eq!(
        parse("<!doctype html><html><body></body></html>"),
        Err(Error::invalid("profile row is missing"))
    );
    assert_eq!(
        parse("<!doctype html><html><body><section class='row1'></section></body></html>"),
        Err(Error::invalid("profile display name is missing"))
    );
    let empty = PROFILE.replace("Reader &amp; Artist", "   ");
    assert_eq!(
        parse(&empty),
        Err(Error::invalid("profile display name is empty"))
    );
}
