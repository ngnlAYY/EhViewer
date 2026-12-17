use super::{
    Authentication, FollowUpPage, FollowUpStep, authentication, follow_up_steps,
    refresh_profile_after_avatar_failure,
};
use crate::session::GallerySite;

#[test]
fn the_follow_up_reads_the_profile_news_and_both_settings_pages() {
    let step = |page, site, flush_cookies, probe| FollowUpStep {
        page,
        site,
        flush_cookies,
        probe,
    };
    let steps = follow_up_steps();
    assert_eq!(
        steps,
        vec![
            step(FollowUpPage::Profile, None, false, false),
            step(FollowUpPage::News, None, false, false),
            step(
                FollowUpPage::UserConfig,
                Some(GallerySite::Public),
                true,
                false
            ),
            step(
                FollowUpPage::UserConfig,
                Some(GallerySite::ExHentai),
                true,
                true
            ),
        ]
    );
    assert_eq!(steps.iter().filter(|step| step.probe).count(), 1);
}

#[test]
fn the_profile_name_wins_and_the_probe_picks_the_site() {
    let committed = |username: Option<&str>, profile_name: Option<&str>, probe_succeeded| {
        authentication(username, profile_name, probe_succeeded)
    };
    let expected = |username: Option<&str>, site| Authentication {
        username: username.map(str::to_owned),
        site,
    };
    assert_eq!(
        committed(Some("identity"), Some("profile"), true),
        expected(Some("profile"), GallerySite::ExHentai)
    );
    assert_eq!(
        committed(Some("identity"), None, false),
        expected(Some("identity"), GallerySite::Public)
    );
    assert_eq!(
        committed(None, Some("profile"), false),
        expected(Some("profile"), GallerySite::Public)
    );
    assert_eq!(
        committed(None, Some(""), false),
        expected(Some(""), GallerySite::Public)
    );
    assert_eq!(
        committed(None, None, false),
        expected(None, GallerySite::Public)
    );
    assert_eq!(
        committed(None, None, true),
        expected(None, GallerySite::ExHentai)
    );
}

#[test]
fn only_a_missing_avatar_refreshes_the_profile() {
    assert!(refresh_profile_after_avatar_failure(Some(404)));
    for http_status in [None, Some(200), Some(403), Some(410), Some(500)] {
        assert!(!refresh_profile_after_avatar_failure(http_status));
    }
}
