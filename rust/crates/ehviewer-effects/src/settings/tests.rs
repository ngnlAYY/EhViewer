use super::Screen;
use crate::sdk::Sdk;

#[test]
fn screens_have_their_actions() {
    assert_eq!(
        Screen::OpenByDefault.action(),
        "android.settings.APP_OPEN_BY_DEFAULT_SETTINGS"
    );
    assert_eq!(
        Screen::ApplicationDetails.action(),
        "android.settings.APPLICATION_DETAILS_SETTINGS"
    );
    assert_eq!(
        Screen::InternetPanel.action(),
        "android.settings.panel.action.INTERNET_CONNECTIVITY"
    );
}

#[test]
fn the_screens_of_one_application_name_its_package() {
    assert_eq!(
        Screen::OpenByDefault.data("a.b").as_deref(),
        Some("package:a.b")
    );
    assert_eq!(
        Screen::ApplicationDetails.data("a.b").as_deref(),
        Some("package:a.b")
    );
    assert_eq!(Screen::InternetPanel.data("a.b"), None);
}

#[test]
fn screens_appear_at_their_api_levels() {
    assert!(!Screen::OpenByDefault.available(Sdk::new(30)));
    assert!(Screen::OpenByDefault.available(Sdk::new(31)));
    assert!(Screen::ApplicationDetails.available(Sdk::new(23)));
    assert!(!Screen::InternetPanel.available(Sdk::new(28)));
    assert!(Screen::InternetPanel.available(Sdk::new(29)));
}
