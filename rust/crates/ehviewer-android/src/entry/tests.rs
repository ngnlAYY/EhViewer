use std::io::{self, ErrorKind, Write as _};

use ehviewer_download::service::Command;
use ehviewer_net::gallery::list_url_parser::GalleryListUrlState;
use ehviewer_screen_rules::shell::destination::Destination;
use ehviewer_screen_rules::shell::intent::{Intent, Shared, Uri};
use ehviewer_screen_rules::shell::{Action, Config, Effect, Platform, State};

use super::{CAPACITY, Data, Entries, Entry, Received, Shortcut, SiteLinks, image_hash};
use crate::documents::memory::{MemoryStore, ROOT};
use crate::documents::{DocumentStore, FileStore};
use crate::service::OPEN_DOWNLOADS_ACTION;

fn data(text: &str, scheme: &str, path: &str) -> Data {
    Data {
        text: text.to_owned(),
        scheme: Some(scheme.to_owned()),
        path: Some(path.to_owned()),
    }
}

fn view(data: Data) -> Received {
    Received {
        action: Some("android.intent.action.VIEW".to_owned()),
        data: Some(data),
        ..Received::default()
    }
}

fn send(mime_type: &str, text: Option<&str>, stream: Option<&str>) -> Received {
    Received {
        action: Some("android.intent.action.SEND".to_owned()),
        mime_type: Some(mime_type.to_owned()),
        text: text.map(str::to_owned),
        stream: stream.map(str::to_owned),
        ..Received::default()
    }
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "compared with Received::entry, which returns an Option"
)]
fn shell(intent: Intent) -> Option<Entry> {
    Some(Entry::Shell(intent))
}

#[test]
fn view_intents_are_classified_by_scheme() {
    assert_eq!(
        view(data("file:///sdcard/a%20b.cbz", "file", "/sdcard/a b.cbz")).entry(),
        shell(Intent::View(Some(Uri::File {
            path: "/sdcard/a b.cbz".to_owned()
        })))
    );
    assert_eq!(
        view(data("content://media/1", "content", "/1")).entry(),
        shell(Intent::View(Some(Uri::Content {
            text: "content://media/1".to_owned()
        })))
    );
    assert_eq!(
        view(data(
            "https://e-hentai.org/g/1/0123456789/",
            "https",
            "/g/1/0123456789/"
        ))
        .entry(),
        shell(Intent::View(Some(Uri::Other {
            text: "https://e-hentai.org/g/1/0123456789/".to_owned()
        })))
    );
    let mut schemeless = data("x", "x", "/x");
    schemeless.scheme = None;
    assert!(matches!(
        view(schemeless).entry(),
        Some(Entry::Shell(Intent::View(Some(Uri::Other { .. }))))
    ));
}

#[test]
fn a_view_intent_without_data_or_a_file_path_is_no_entry() {
    let mut empty = view(data("", "https", ""));
    empty.data = None;
    assert_eq!(empty.entry(), None);
    let mut pathless = data("file:", "file", "");
    pathless.path = None;
    assert_eq!(view(pathless).entry(), None);
}

#[test]
fn send_intents_carry_text_or_an_image() {
    assert_eq!(
        send("text/plain", Some("cats"), None).entry(),
        shell(Intent::Send(Shared::Text(Some("cats".to_owned()))))
    );
    assert_eq!(
        send("image/png", None, Some("content://media/2")).entry(),
        shell(Intent::Send(Shared::Image(Some(
            "content://media/2".to_owned()
        ))))
    );
    for ignored in [
        send("text/plain", None, Some("content://x")),
        send("image/png", Some("cats"), None),
        send("application/pdf", Some("cats"), Some("content://x")),
        Received {
            action: Some("android.intent.action.SEND".to_owned()),
            ..Received::default()
        },
    ] {
        assert_eq!(ignored.entry(), None);
    }
}

#[test]
fn the_download_notification_and_the_shortcuts_make_entries() {
    let open = |clear| Received {
        action: Some(OPEN_DOWNLOADS_ACTION.to_owned()),
        clear,
        ..Received::default()
    };
    assert_eq!(
        open(true).entry(),
        shell(Intent::StartDownloadScene {
            clear_download_service: true
        })
    );
    assert_eq!(
        open(false).entry(),
        shell(Intent::StartDownloadScene {
            clear_download_service: false
        })
    );
    for (action, shortcut, command) in [
        ("start_all", Shortcut::StartAll, Command::StartAll),
        ("stop_all", Shortcut::StopAll, Command::StopAll),
    ] {
        let received = Received {
            action: Some(action.to_owned()),
            ..Received::default()
        };
        assert_eq!(received.entry(), Some(Entry::Shortcut(shortcut)));
        assert_eq!(shortcut.action(), action);
        assert_eq!(Shortcut::from_action(action), Some(shortcut));
        assert_eq!(shortcut.command(), command);
    }
    assert_eq!(Shortcut::from_action("start"), None);
}

#[test]
fn the_launcher_and_unknown_intents_make_no_entry() {
    assert_eq!(Received::default().entry(), None);
    for action in ["android.intent.action.MAIN", "something.else"] {
        let received = Received {
            action: Some(action.to_owned()),
            ..Received::default()
        };
        assert_eq!(received.entry(), None);
    }
}

#[test]
fn the_queue_keeps_the_newest_entries_in_order() {
    let entries = Entries::new();
    assert_eq!(entries.take(), [] as [_; 0]);
    for number in 0..=CAPACITY {
        entries.push(Entry::Shell(Intent::StartDownloadScene {
            clear_download_service: number % 2 == 0,
        }));
    }
    entries.push(Entry::Shortcut(Shortcut::StopAll));
    let taken = entries.take();
    assert_eq!(taken.len(), CAPACITY);
    assert_eq!(taken.last(), Some(&Entry::Shortcut(Shortcut::StopAll)));
    assert_eq!(entries.take(), [] as [_; 0]);
}

#[test]
fn shortcuts_start_their_commands_and_leave_the_other_entries() {
    let entries = Entries::new();
    let link = Entry::Shell(Intent::StartDownloadScene {
        clear_download_service: false,
    });
    entries.push(Entry::Shortcut(Shortcut::StartAll));
    entries.push(link.clone());
    entries.push(Entry::Shortcut(Shortcut::StopAll));
    let mut started = Vec::new();
    entries.apply_shortcuts(|command| started.push(command));
    assert_eq!(started, [Command::StartAll, Command::StopAll]);
    assert_eq!(entries.take(), [link]);
    entries.apply_shortcuts(|_| unreachable!("no shortcut waits"));
}

fn config() -> Config {
    Config {
        need_sign_in: false,
        launch_page: 0,
        has_network: true,
        benchmark: false,
        authentication_supported: false,
        app_link_verify_tip_shown: true,
        metered_warning: false,
        platform: Platform {
            at_least_r: true,
            at_least_q: true,
            at_least_s: true,
        },
    }
}

/// The effects the shell returns for an entry's intent.
fn opened(entry: Option<Entry>) -> Vec<Effect<GalleryListUrlState>> {
    let Some(Entry::Shell(intent)) = entry else {
        panic!("a shell entry")
    };
    let (mut state, _) = State::create(config(), None, Intent::Main).unwrap();
    state.update(&SiteLinks, Action::Initialized);
    state.update(&SiteLinks, Action::NewIntent(intent))
}

fn destination(effects: &[Effect<GalleryListUrlState>]) -> &Destination<GalleryListUrlState> {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::Navigate { destination, .. } => Some(destination),
            _ => None,
        })
        .expect("a navigation")
}

#[test]
fn site_links_open_a_gallery_a_page_or_a_list() {
    let link = |text: &str| opened(view(data(text, "https", "/")).entry());
    assert_eq!(
        destination(&link("https://e-hentai.org/g/618395/0439fa3666/")),
        &Destination::GalleryDetail {
            gid: 618_395,
            token: "0439fa3666".to_owned(),
            page: 0
        }
    );
    assert_eq!(
        destination(&link("https://exhentai.org/s/0123456789/618395-3")),
        &Destination::Progress {
            gid: 618_395,
            page_token: "0123456789".to_owned(),
            page_index: 2
        }
    );
    let Destination::GalleryList(list) =
        destination(&link("https://e-hentai.org/tag/female%3Acat")).clone()
    else {
        panic!("a list")
    };
    assert_eq!(
        (list.mode, list.keyword.as_deref()),
        (2, Some("female:cat"))
    );
}

#[test]
fn a_link_the_grammars_reject_asks_for_its_text() {
    let effects = opened(view(data("https://example.org/", "https", "/")).entry());
    assert!(effects.contains(&Effect::PromptUrlText {
        initial: "https://example.org/".to_owned()
    }));
}

#[test]
fn archives_open_in_the_reader_by_path_or_uri() {
    let effects = opened(view(data("file:///a.cbz", "file", "/a.cbz")).entry());
    assert_eq!(
        destination(&effects),
        &Destination::ReaderArchive {
            source: "/a.cbz".to_owned()
        }
    );
    let effects = opened(view(data("content://m/1", "content", "/1")).entry());
    assert_eq!(
        destination(&effects),
        &Destination::ReaderArchive {
            source: "content://m/1".to_owned()
        }
    );
}

#[test]
fn shared_text_is_a_link_or_a_keyword_search() {
    let effects = opened(
        send(
            "text/plain",
            Some("https://e-hentai.org/g/1/0123456789/"),
            None,
        )
        .entry(),
    );
    assert!(matches!(
        destination(&effects),
        Destination::GalleryDetail { gid: 1, .. }
    ));
    let effects = opened(send("text/plain", Some("long hair"), None).entry());
    let Destination::GalleryList(list) = destination(&effects).clone() else {
        panic!("a list")
    };
    assert_eq!((list.mode, list.keyword.as_deref()), (0, Some("long hair")));
}

#[test]
fn a_shared_image_is_hashed_and_searched() {
    let effects = opened(send("image/jpeg", None, Some("content://m/9")).entry());
    assert!(effects.contains(&Effect::HashImage {
        stream: "content://m/9".to_owned()
    }));
    let list = ehviewer_screen_rules::shell::destination::Links::image_search_list(
        &SiteLinks,
        "da39a3ee5e6b4b0d3255bfef95601890afd80709",
    );
    assert_eq!(list.mode, 4);
    assert_eq!(
        list.image_hash.as_deref(),
        Some("da39a3ee5e6b4b0d3255bfef95601890afd80709")
    );
}

#[test]
fn site_links_reject_the_other_grammar() {
    use ehviewer_screen_rules::shell::destination::Links;
    assert_eq!(
        SiteLinks.page("https://e-hentai.org/g/1/0123456789/", true),
        None
    );
    assert_eq!(
        SiteLinks.detail("https://e-hentai.org/s/0123456789/1-1", true),
        None
    );
    assert_eq!(SiteLinks.list("not a url"), None);
}

#[test]
fn an_image_is_hashed_from_a_file_uri_or_a_content_uri() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("a b.png");
    std::fs::write(&path, b"abc").unwrap();
    let uri = url::Url::from_file_path(&path).unwrap();
    let content = MemoryStore::default();
    let id = content.create_file(ROOT, "x.png", "image/png").unwrap();
    content.writer(&id).unwrap().write_all(b"abc").unwrap();
    let expected = "a9993e364706816aba3e25717850c26c9cd0d89d";
    assert_eq!(
        image_hash(&FileStore, &content, uri.as_str()).unwrap(),
        expected
    );
    assert_eq!(image_hash(&FileStore, &content, &id).unwrap(), expected);
    let error: io::Error = image_hash(&FileStore, &content, "file:///no/such/image").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotFound);
}

#[test]
fn the_shell_takes_its_intents_and_leaves_the_shortcuts() {
    let entries = Entries::new();
    entries.push(Entry::Shell(Intent::Main));
    entries.push(Entry::Shortcut(Shortcut::StopAll));
    entries.push(Entry::Shell(Intent::Other));
    assert_eq!(entries.take_shell(), [Intent::Main, Intent::Other]);
    assert_eq!(entries.take_shell(), [] as [_; 0]);
    assert_eq!(entries.take(), [Entry::Shortcut(Shortcut::StopAll)]);
}
