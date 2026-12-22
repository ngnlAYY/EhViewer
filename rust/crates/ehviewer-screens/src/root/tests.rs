use ehviewer_domain::destination::Screen;

use super::{Root, SignInGate, drawer_screen};

#[test]
fn the_gate_is_closed_until_the_session_signs_in() {
    let mut root = Root::new(true);
    assert_eq!(root.gate(), SignInGate::Closed);
    assert!(root.signed_in());
    assert_eq!(root.gate(), SignInGate::Open);
    assert!(!root.signed_in());
    assert_eq!(Root::new(false).gate(), SignInGate::Open);
}

#[test]
fn the_lists_the_favourites_the_history_and_the_downloads_use_the_drawer() {
    for screen in [
        Screen::HomePage,
        Screen::Subscription,
        Screen::Whatshot,
        Screen::Toplist,
        Screen::GalleryList,
        Screen::Favourites,
        Screen::History,
        Screen::Downloads,
    ] {
        assert!(drawer_screen(screen), "{screen:?}");
    }
    for screen in [
        Screen::SignIn,
        Screen::Settings,
        Screen::GalleryDetail,
        Screen::Reader,
    ] {
        assert!(!drawer_screen(screen), "{screen:?}");
    }
}

#[test]
fn the_url_prompt_holds_its_text_until_it_closes() {
    let mut root = Root::new(false);
    assert_eq!(root.url_prompt(), None);
    root.prompt("https://example.org/x".to_owned());
    assert_eq!(root.url_prompt(), Some("https://example.org/x"));
    root.close_prompt();
    assert_eq!(root.url_prompt(), None);
}
