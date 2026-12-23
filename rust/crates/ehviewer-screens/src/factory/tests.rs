use ehviewer_domain::destination::Screen;
use ehviewer_effects::event::{Event, Ticket};
use ehviewer_effects::request::{Request, Uri};
use ehviewer_screen_rules::shell::back::BackTarget;
use ehviewer_screen_rules::shell::intent::Intent;
use ehviewer_screen_rules::shell::{Action, Config, Platform};

use super::Screens;
use crate::downloads::DownloadsModel;
use crate::env::Failure;
use crate::favorites::FavoritesModel;
use crate::gallery_list::GalleryListModel;
use crate::history::HistoryModel;
use crate::image_search::ImageSearchModel;
use crate::navigator::{Navigator, Target};
use crate::search_bar::Searching as _;
use crate::settings::{FilterModel, LicensesModel, SitePageModel};
use crate::sign_in::{REGISTRATION_URL, SignInModel};
use crate::testing::{Call, Host, gallery, page, settle};
use crate::web_view_sign_in::WebViewSignInModel;

fn config(need_sign_in: bool) -> Config {
    Config {
        need_sign_in,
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

fn start(host: &std::sync::Arc<Host>, need_sign_in: bool) -> Navigator {
    Navigator::start(
        host.clone(),
        Box::new(Screens),
        host.take_events(),
        config(need_sign_in),
        None,
        Intent::Main,
    )
    .unwrap()
    .0
}

#[tokio::test(start_paused = true)]
async fn the_sign_in_destination_has_the_sign_in_model() {
    let host = Host::new();
    let mut navigator = start(&host, true);
    let id = navigator.stack()[0].id();

    let model = navigator.model_mut::<SignInModel>(id).unwrap();
    model.set_username("reader".to_owned());
    model.set_password("hunter2".to_owned());
    assert!(
        host.account
            .sign_in
            .expect()
            .send(Err(Failure::new("no")))
            .is_ok()
    );
    model.submit();
    settle().await;
    navigator.pump();

    assert_eq!(
        host.account.calls(),
        [Call::SignIn("reader".to_owned(), "hunter2".to_owned())]
    );
    let dialog = navigator.model::<SignInModel>(id).unwrap().view().dialog;
    assert_eq!(dialog.unwrap().failure.message(), "no");
    let saved = navigator.save();
    assert!(matches!(
        saved.entries[0].saved,
        Some(crate::navigator::Saved::SignIn(_))
    ));
}

#[tokio::test(start_paused = true)]
async fn the_links_go_through_the_platform_and_the_stack() {
    let host = Host::with_page();
    assert!(
        host.account
            .begin
            .expect()
            .send(Err(Failure::new("store")))
            .is_ok()
    );
    let mut navigator = start(&host, true);
    let id = navigator.stack()[0].id();

    let model = navigator.model_mut::<SignInModel>(id).unwrap();
    model.open_registration();
    model.open_web_view();
    navigator.pump();

    assert_eq!(
        host.effects.requests(),
        [Request::OpenUrl(REGISTRATION_URL.to_owned())]
    );
    let stack = navigator.stack();
    assert_eq!(stack.len(), 2);
    assert_eq!(*stack[1].destination(), Target::WebViewSignIn);
    assert_eq!(navigator.shell().current(), Screen::WebViewSignIn);
    assert!(
        navigator
            .model::<WebViewSignInModel>(stack[1].id())
            .is_some()
    );
}

#[tokio::test(start_paused = true)]
async fn the_gallery_list_destinations_have_the_list_model() {
    let host = Host::new();
    let first = host.lists.pages.expect();
    let mut navigator = start(&host, false);
    let home = navigator.stack()[0].id();
    assert!(navigator.model::<SignInModel>(home).is_none());
    assert!(navigator.model::<GalleryListModel>(home).is_some());
    settle().await;
    first.send(Ok(page(0..3, None, None))).unwrap();
    settle().await;
    navigator.pump();
    assert_eq!(
        navigator
            .model::<GalleryListModel>(home)
            .unwrap()
            .rows()
            .len(),
        3
    );

    host.lists.pages.expect();
    navigator.navigate(Target::Settings, false);
    let settings = navigator.stack()[1].id();
    assert!(navigator.model::<GalleryListModel>(settings).is_none());

    host.lists.pages.expect();
    navigator.navigate(Target::Toplist, false);
    host.lists.pages.expect();
    navigator.navigate(Target::Whatshot, false);
    host.lists.pages.expect();
    navigator.navigate(Target::Subscription, false);
    host.lists.pages.expect();
    navigator.navigate(
        Target::GalleryList(
            ehviewer_net::gallery::list_url_parser::parse("https://e-hentai.org/tag/female%3Acat")
                .unwrap()
                .unwrap(),
        ),
        false,
    );
    let saved = navigator.save();
    assert!(matches!(
        saved.entries[5].saved,
        Some(crate::navigator::Saved::GalleryList(_))
    ));
}

#[tokio::test(start_paused = true)]
async fn a_list_closes_the_side_sheet_through_the_shell() {
    let host = Host::new();
    host.lists.pages.expect();
    let mut navigator = start(&host, false);
    let id = navigator.stack()[0].id();
    navigator.dispatch(Action::SideSheetSettled { open: true });
    assert_eq!(
        navigator.shell().back_target(false, false),
        BackTarget::SideSheet
    );
    host.lists.pages.expect();
    navigator
        .model_mut::<GalleryListModel>(id)
        .unwrap()
        .pick_toplist("12");
    navigator.pump();
    assert_ne!(
        navigator.shell().back_target(false, false),
        BackTarget::SideSheet
    );
}

#[tokio::test(start_paused = true)]
async fn the_image_search_picks_an_image_and_opens_its_list() {
    let host = Host::new();
    host.lists.pages.expect();
    let hash = host.searches.hashes.expect();
    let mut navigator = start(&host, false);
    navigator.navigate(Target::ImageSearch, false);
    let id = navigator.stack()[1].id();
    assert_eq!(navigator.shell().current(), Screen::ImageSearch);

    navigator
        .model_mut::<ImageSearchModel>(id)
        .unwrap()
        .select_image();
    navigator.pump();
    assert_eq!(host.effects.requests(), [Request::PickImage]);
    host.sink.send(Event::Picked {
        ticket: Ticket::new(0),
        uri: Some(Uri::new("content://image/1")),
    });
    settle().await;
    navigator.pump();
    let saved = navigator.save();
    assert_eq!(
        saved.entries[1].saved,
        Some(crate::navigator::Saved::ImageSearch(Some(
            "content://image/1".to_owned()
        )))
    );

    host.lists.pages.expect();
    navigator
        .model_mut::<ImageSearchModel>(id)
        .unwrap()
        .search();
    settle().await;
    hash.send(Ok("0123abcd".to_owned())).unwrap();
    settle().await;
    navigator.pump();
    let stack = navigator.stack();
    assert_eq!(stack.len(), 3);
    assert!(matches!(
        stack[2].destination(),
        Target::GalleryList(list) if list.image_hash.as_deref() == Some("0123abcd")
    ));
}

#[tokio::test(start_paused = true)]
async fn the_detail_and_progress_destinations_have_their_models() {
    use crate::gallery_detail::GalleryDetailModel;
    use crate::progress::ProgressModel;

    let host = Host::new();
    let _fetch = host.details.fetches.expect();
    let _token = host.details.tokens.expect();
    let mut navigator = start(&host, false);
    navigator.navigate(
        Target::GalleryDetail {
            gid: 5,
            token: "token5".to_owned(),
            page: 0,
        },
        false,
    );
    navigator.navigate(
        Target::Progress {
            gid: 5,
            page_token: "pagetoken".to_owned(),
            page_index: 2,
        },
        false,
    );
    let stack = navigator.stack();
    assert!(
        navigator
            .model::<GalleryDetailModel>(stack[1].id())
            .is_some()
    );
    assert!(navigator.model::<ProgressModel>(stack[2].id()).is_some());
    let saved = navigator.save();
    assert!(matches!(
        saved.entries[1].saved,
        Some(crate::navigator::Saved::GalleryDetail(_))
    ));
    assert!(matches!(
        saved.entries[2].saved,
        Some(crate::navigator::Saved::Progress(_))
    ));
}

#[tokio::test(start_paused = true)]
async fn a_gallery_opened_from_a_list_shows_its_row_until_the_page_loads() {
    use crate::gallery_detail::{Body, Detail, GalleryDetailModel};

    let host = Host::new();
    let rows = host.lists.pages.expect();
    let fetch = host.details.fetches.expect();
    let mut navigator = start(&host, false);
    let home = navigator.stack()[0].id();
    settle().await;
    rows.send(Ok(page(5..6, None, None))).unwrap();
    settle().await;
    navigator.pump();

    navigator
        .model_mut::<GalleryListModel>(home)
        .unwrap()
        .open(0);
    navigator.pump();
    let detail = navigator.stack()[1].id();
    let body = navigator
        .model::<GalleryDetailModel>(detail)
        .unwrap()
        .view()
        .body;
    let Body::Content(content) = body else {
        panic!("the row is not shown: {body:?}");
    };
    assert_eq!(content.detail, Detail::Loading);
    assert_eq!(content.gallery.title, gallery(5).title);

    fetch.send(Err(Failure::new("offline"))).unwrap();
    settle().await;
    navigator.pump();
    assert_eq!(*host.details.history.lock().unwrap(), [5]);
}

#[tokio::test(start_paused = true)]
async fn a_linked_page_and_the_comments_have_their_models() {
    use crate::gallery_comments::GalleryCommentsModel;
    use crate::gallery_detail::{Dialog, GalleryDetailModel};
    use crate::navigator::Saved;
    use crate::testing::{detail_page, previews};

    let host = Host::new();
    host.details
        .cache
        .lock()
        .unwrap()
        .insert(5, std::sync::Arc::new(detail_page(5, previews(0, 2), 2)));
    let mut navigator = start(&host, false);
    navigator.navigate(
        Target::GalleryDetail {
            gid: 5,
            token: "token5".to_owned(),
            page: 4,
        },
        false,
    );
    navigator.navigate(Target::GalleryComments { gid: 5 }, false);
    let stack = navigator.stack();
    let detail = navigator
        .model::<GalleryDetailModel>(stack[1].id())
        .unwrap();
    assert_eq!(detail.view().dialog, Some(Dialog::ReadFrom { page: 4 }));
    assert!(
        navigator
            .model::<GalleryCommentsModel>(stack[2].id())
            .is_some()
    );
    assert_eq!(
        navigator.save().entries[2].saved,
        Some(Saved::GalleryComments { commenting: false })
    );
}

#[tokio::test(start_paused = true)]
async fn reading_a_gallery_opens_the_reader_and_leaving_it_stores_the_progress() {
    use ehviewer_reader::loader::ReadProgress;

    use crate::gallery_detail::GalleryDetailModel;
    use crate::navigator::Saved;
    use crate::reader::ReaderModel;
    use crate::testing::{detail_page, loader, opened, previews};

    let host = Host::new();
    host.details
        .cache
        .lock()
        .unwrap()
        .insert(5, std::sync::Arc::new(detail_page(5, previews(0, 2), 2)));
    let (pages, probe) = loader(4, Some(5), 0);
    let answer = host.readers.galleries.expect();
    let mut navigator = start(&host, false);
    navigator.navigate(
        Target::GalleryDetail {
            gid: 5,
            token: "token5".to_owned(),
            page: 0,
        },
        false,
    );
    let detail = navigator.stack()[1].id();
    navigator
        .model_mut::<GalleryDetailModel>(detail)
        .unwrap()
        .read();
    navigator.pump();
    let stack = navigator.stack();
    assert_eq!(stack.len(), 3);
    assert!(matches!(
        stack[2].destination(),
        Target::Reader { gid: 5, .. }
    ));
    let reader = stack[2].id();
    assert!(navigator.model::<ReaderModel>(reader).is_some());

    assert!(answer.send(opened(pages, gallery(5))).is_ok());
    settle().await;
    navigator.pump();
    navigator
        .model_mut::<ReaderModel>(reader)
        .unwrap()
        .page_shown(2);
    assert_eq!(
        navigator.save().entries[2].saved,
        Some(Saved::Reader {
            gallery_id: Some(5),
            page: 2
        })
    );

    navigator.pop();
    assert!(probe.closed.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(
        *host.readers.progress.lock().unwrap(),
        [ReadProgress {
            gallery_id: 5,
            page: 2
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn an_archive_destination_has_the_reader_model() {
    use crate::reader::ReaderModel;

    let host = Host::new();
    let _answer = host.readers.archives.expect();
    let mut navigator = start(&host, false);
    navigator.navigate(
        Target::ReaderArchive {
            source: "/books/a.cbz".to_owned(),
        },
        false,
    );
    let id = navigator.stack()[1].id();
    assert!(navigator.model::<ReaderModel>(id).is_some());
}

#[tokio::test(start_paused = true)]
async fn the_downloads_destination_has_the_downloads_model() {
    let host = Host::new();
    host.lists.pages.expect();
    let mut navigator = start(&host, false);
    navigator.navigate(Target::Downloads, false);
    let id = navigator.stack()[1].id();
    assert!(navigator.model::<DownloadsModel>(id).is_some());
    navigator
        .model_mut::<DownloadsModel>(id)
        .unwrap()
        .select_group(Some("a"));
    navigator.pump();
    let saved = navigator.save();
    assert!(matches!(
        saved.entries[1].saved,
        Some(crate::navigator::Saved::Downloads(_))
    ));
}

#[tokio::test(start_paused = true)]
async fn the_favourites_destination_has_the_favorites_model() {
    let host = Host::new();
    host.lists.pages.expect();
    let mut navigator = start(&host, false);
    navigator.navigate(Target::Favourites, false);
    let id = navigator.stack()[1].id();
    assert!(navigator.model::<FavoritesModel>(id).is_some());
    navigator
        .model_mut::<FavoritesModel>(id)
        .unwrap()
        .search_applied("word");
    navigator.pump();
    let saved = navigator.save();
    assert!(matches!(
        saved.entries[1].saved,
        Some(crate::navigator::Saved::Favorites(_))
    ));
}

#[tokio::test(start_paused = true)]
async fn the_history_destination_has_the_history_model() {
    let host = Host::new();
    host.lists.pages.expect();
    let mut navigator = start(&host, false);
    navigator.navigate(Target::History, false);
    let id = navigator.stack()[1].id();
    navigator
        .model_mut::<HistoryModel>(id)
        .unwrap()
        .search_submitted("cats");
    settle().await;
    navigator.pump();
    let saved = navigator.save();
    assert!(matches!(
        saved.entries[1].saved,
        Some(crate::navigator::Saved::History(_))
    ));
}

#[tokio::test(start_paused = true)]
async fn the_remaining_settings_destinations_have_their_models() {
    let host = Host::with_page();
    let mut navigator = start(&host, false);
    for (destination, check) in [
        (Target::Filter, 0),
        (Target::MyTags, 1),
        (Target::UserConfig, 1),
        (Target::Licenses, 2),
    ] {
        navigator.navigate(destination, false);
        let id = navigator.stack().last().unwrap().id();
        let found = match check {
            0 => navigator.model::<FilterModel>(id).is_some(),
            1 => navigator.model::<SitePageModel>(id).is_some(),
            _ => navigator.model::<LicensesModel>(id).is_some(),
        };
        assert!(found);
    }
}
