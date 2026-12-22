use ehviewer_domain::destination::Destination;
use ehviewer_domain::settings::catalog;
use ehviewer_effects::request::Request;
use ehviewer_screen_rules::eh_settings::FavSlotSummary;

use super::StoredRows;
use super::eh::{Dialog, EhModel, Notice};
use super::rows::{Id, Kind, Summary};
use super::support::{context, find, ids};
use crate::env::Failure;
use crate::navigator::{Answer, Command, Model, Saved};
use crate::testing::{ConfigCall, Host, settle};

fn model(host: &std::sync::Arc<Host>) -> EhModel {
    EhModel::new(&context(host))
}

#[tokio::test(start_paused = true)]
async fn a_guest_sees_the_look_and_list_rows_only() {
    let host = Host::new();
    let model = model(&host);
    assert_eq!(
        ids(&model.view().rows),
        [
            Id::DefaultFavoriteSlot,
            Id::DarkTheme,
            Id::BlackDarkTheme,
            Id::HarmonizeCategoryColor,
            Id::LaunchPage,
            Id::ListMode,
            Id::ListThumbSize,
            Id::DetailSize,
            Id::ThumbColumns,
            Id::ShowGalleryPages,
            Id::ShowReadingProgress,
            Id::ShowVoteStatus,
            Id::ShowComments,
            Id::CommentThreshold,
            Id::Filter,
            Id::MeteredNetworkWarning,
        ]
    );
    assert_eq!(model.saved(), Saved::Blank);
}

#[tokio::test(start_paused = true)]
async fn an_account_adds_its_rows_and_the_options_hide_their_dependents() {
    let host = Host::new();
    host.configuration.sign_in(false);
    host.configuration.translatable();
    host.configuration.put_number(catalog::LIST_MODE, 1);
    host.configuration.put_flag(catalog::SHOW_COMMENTS, false);
    let model = model(&host);
    let rows = model.view().rows;
    assert_eq!(
        ids(&rows),
        [
            Id::Account,
            Id::GallerySite,
            Id::UserConfig,
            Id::MyTags,
            Id::DefaultFavoriteSlot,
            Id::DarkTheme,
            Id::BlackDarkTheme,
            Id::HarmonizeCategoryColor,
            Id::LaunchPage,
            Id::ListMode,
            Id::ThumbColumns,
            Id::ShowGalleryPages,
            Id::ShowReadingProgress,
            Id::ShowVoteStatus,
            Id::ShowComments,
            Id::ShowTagTranslations,
            Id::TagTranslationsSource,
            Id::Filter,
            Id::MeteredNetworkWarning,
            Id::ShowJpnTitle,
            Id::RequestNews,
            Id::HideHvEvents,
        ]
    );
    assert_eq!(
        find(&rows, Id::Account).summary,
        Summary::Text("Name".to_owned())
    );
    assert_eq!(find(&rows, Id::MyTags).summary, Summary::Fixed);
    assert_eq!(
        find(&rows, Id::TagTranslationsSource).kind,
        Kind::Link(None)
    );

    host.configuration.put_flag(catalog::REQUEST_NEWS, true);
    assert!(ids(&model.view().rows).contains(&Id::RequestNewsTime));
}

#[tokio::test(start_paused = true)]
async fn the_favorites_row_names_the_stored_slot() {
    let host = Host::new();
    let model = model(&host);
    let summary = |model: &EhModel| {
        find(&model.view().rows, Id::DefaultFavoriteSlot)
            .summary
            .clone()
    };
    assert_eq!(
        summary(&model),
        Summary::FavoriteSlot(FavSlotSummary::Warning)
    );
    host.configuration
        .put_number(catalog::DEFAULT_FAVORITE_SLOT, -1);
    assert_eq!(
        summary(&model),
        Summary::FavoriteSlot(FavSlotSummary::Local)
    );
    host.configuration
        .put_number(catalog::DEFAULT_FAVORITE_SLOT, 3);
    assert_eq!(
        summary(&model),
        Summary::FavoriteSlot(FavSlotSummary::Slot(3))
    );
}

#[tokio::test(start_paused = true)]
async fn signing_out_asks_first_and_reports_a_failure() {
    let host = Host::new();
    host.configuration.sign_in(false);
    let mut model = model(&host);
    model.tap(Id::Account);
    assert_eq!(
        model.view().dialog,
        Some(Dialog::SignOut {
            cookies: vec![("ipb_member_id".to_owned(), "1".to_owned())],
            clear_igneous: false
        })
    );
    model.confirm_sign_out();
    assert_eq!(model.view().dialog, None);
    settle().await;
    model.pump();
    assert_eq!(host.configuration.calls(), [ConfigCall::SignOut]);
    assert_eq!(model.view().notice, None);

    host.configuration.fail("sign_out");
    model.tap(Id::Account);
    model.confirm_sign_out();
    settle().await;
    model.pump();
    assert_eq!(
        model.view().notice,
        Some(Notice::Failed(Failure::new("sign_out")))
    );
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn the_dialog_offers_to_clear_the_restricted_hosts_cookie() {
    let host = Host::new();
    host.configuration.sign_in(true);
    let mut model = model(&host);
    model.tap(Id::Account);
    assert!(matches!(
        model.view().dialog,
        Some(Dialog::SignOut {
            clear_igneous: true,
            ..
        })
    ));
    model.clear_igneous();
    assert_eq!(host.configuration.calls(), [ConfigCall::ClearIgneous]);
    model.tap(Id::Account);
    model.dismiss();
    assert_eq!(model.view().dialog, None);
}

#[tokio::test(start_paused = true)]
async fn the_default_favorites_slot_is_picked_from_the_slots_on_offer() {
    let host = Host::new();
    let mut model = model(&host);
    model.tap(Id::DefaultFavoriteSlot);
    assert_eq!(
        model.view().dialog,
        Some(Dialog::FavoriteSlot {
            names: Vec::new(),
            selected: 0
        })
    );
    model.pick_favorite_slot(1);
    assert_eq!(
        host.configuration.calls(),
        [ConfigCall::Number(catalog::DEFAULT_FAVORITE_SLOT.key, -1)]
    );

    host.configuration.sign_in(false);
    host.configuration
        .put_number(catalog::DEFAULT_FAVORITE_SLOT, 4);
    model.tap(Id::DefaultFavoriteSlot);
    let Some(Dialog::FavoriteSlot { names, selected }) = model.view().dialog else {
        panic!("no dialog");
    };
    assert_eq!((names.len(), selected), (10, 6));
    model.pick_favorite_slot(11);
    assert_eq!(
        host.configuration.calls().last(),
        Some(&ConfigCall::Number(catalog::DEFAULT_FAVORITE_SLOT.key, 9))
    );
    model.pick_favorite_slot(12);
    assert!(matches!(model.view().notice, Some(Notice::Failed(_))));
}

#[tokio::test(start_paused = true)]
async fn the_news_time_is_picked_and_the_check_scheduled() {
    let host = Host::new();
    host.configuration.sign_in(false);
    let mut model = model(&host);
    model.set_switch(Id::RequestNews, true);
    assert_eq!(host.configuration.calls(), [ConfigCall::News(true, 0)]);

    host.configuration.put_flag(catalog::REQUEST_NEWS, true);
    host.configuration
        .put_number(catalog::REQUEST_NEWS_TIME, 3661);
    model.tap(Id::RequestNewsTime);
    assert_eq!(
        model.view().dialog,
        Some(Dialog::NewsTime { hour: 1, minute: 1 })
    );
    model.pick_news_time(7, 30);
    assert_eq!(
        host.configuration.calls().last(),
        Some(&ConfigCall::News(true, 27_000))
    );
    model.pick_news_time(24, 0);
    assert!(matches!(model.view().notice, Some(Notice::Failed(_))));
    host.configuration.fail("news");
    model.set_switch(Id::RequestNews, false);
    assert_eq!(
        model.view().notice,
        Some(Notice::Failed(Failure::new("news")))
    );
}

#[tokio::test(start_paused = true)]
async fn a_new_gallery_site_goes_through_the_site_call() {
    let host = Host::new();
    host.configuration.sign_in(false);
    let mut model = model(&host);
    model.choose(Id::GallerySite, 1);
    settle().await;
    model.pump();
    assert_eq!(host.configuration.calls(), [ConfigCall::Site(1)]);
    assert_eq!(model.view().notice, None);

    host.configuration.fail("site");
    model.choose(Id::GallerySite, 0);
    settle().await;
    model.pump();
    assert_eq!(
        model.view().notice,
        Some(Notice::Failed(Failure::new("site")))
    );
    model.dismiss_notice();
    model.choose(Id::GallerySite, 5);
    assert!(matches!(model.view().notice, Some(Notice::Failed(_))));
}

#[tokio::test(start_paused = true)]
async fn the_other_rows_store_their_values() {
    let host = Host::new();
    let mut model = model(&host);
    model.set_switch(Id::BlackDarkTheme, true);
    model.choose(Id::DarkTheme, 2);
    model.slide(Id::ListThumbSize, 23);
    assert_eq!(
        host.configuration.calls(),
        [
            ConfigCall::Flag(catalog::BLACK_DARK_THEME.key, true),
            ConfigCall::Number(catalog::THEME.key, 2),
            ConfigCall::Number(catalog::LIST_THUMB_SIZE.key, 25),
        ]
    );
    let rows = model.view().rows;
    assert_eq!(
        find(&rows, Id::BlackDarkTheme).kind,
        Kind::Switch { checked: true }
    );
    host.configuration.fail("set");
    model.slide(Id::ThumbColumns, 5);
    assert!(matches!(model.view().notice, Some(Notice::Failed(_))));
}

#[tokio::test(start_paused = true)]
async fn the_filter_user_config_and_my_tags_rows_open_their_pages() {
    let host = Host::new();
    let mut model = model(&host);
    for (id, destination) in [
        (Id::Filter, Destination::Filter),
        (Id::UserConfig, Destination::UserConfig),
        (Id::MyTags, Destination::MyTags),
    ] {
        model.tap(id);
        assert_eq!(
            model.pump(),
            [Command::Navigate {
                destination,
                single_top: false
            }]
        );
    }
}

#[tokio::test(start_paused = true)]
async fn links_open_in_the_browser_and_other_rows_do_nothing() {
    let host = Host::new();
    let mut model = model(&host);
    model.open_link("https://tags.test".to_owned());
    model.tap(Id::ThumbColumns);
    model.answered(0, Answer::Done);
    assert_eq!(model.view().notice, None);
    assert_eq!(
        model.pump(),
        [Command::Platform {
            request: Request::OpenUrl("https://tags.test".to_owned()),
            tag: 0
        }]
    );
    assert_eq!(model.view().dialog, None);
    model.answered(0, Answer::Failed(ehviewer_effects::port::Error::NoHandler));
    assert_eq!(
        model.view().notice,
        Some(Notice::Failed(Failure::keyed(
            ehviewer_i18n::Str::NoBrowserInstalled
        )))
    );
}

#[tokio::test(start_paused = true)]
async fn the_cookies_are_copied_as_a_secret_only_while_the_dialog_shows() {
    let host = Host::new();
    host.configuration.sign_in(false);
    let mut model = model(&host);
    model.copy_cookies();
    assert_eq!(model.pump(), []);
    model.tap(Id::Account);
    model.copy_cookies();
    assert_eq!(
        model.pump(),
        [Command::Platform {
            request: Request::CopyText {
                text: "ipb_member_id: 1".to_owned(),
                sensitive: true,
            },
            tag: 0,
        }]
    );
}
