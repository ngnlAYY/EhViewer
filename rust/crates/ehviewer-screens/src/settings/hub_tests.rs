use ehviewer_screen_rules::shell::destination::Destination;
use ehviewer_screen_rules::shell::intent::Intent;
use ehviewer_screen_rules::shell::{Config, Platform};

use super::rows::{Id, Kind};
use super::support::{context, ids};
use super::{AboutModel, AdvancedModel, DownloadModel, EhModel, PrivacyModel, SettingsModel};
use crate::factory::Screens;
use crate::navigator::{Answer, Command, Model, Navigator, Saved, Target};
use crate::testing::Host;

#[tokio::test(start_paused = true)]
async fn the_hub_lists_the_pages_and_opens_each() {
    let host = Host::new();
    let mut model = SettingsModel::new(&context(&host));
    let rows = model.rows();
    assert_eq!(
        ids(&rows),
        [Id::Eh, Id::Download, Id::Privacy, Id::Advanced, Id::About]
    );
    assert!(rows.iter().all(|row| row.kind == Kind::Page));
    for (id, destination) in [
        (Id::Eh, Destination::EhSettings),
        (Id::Download, Destination::DownloadSettings),
        (Id::Privacy, Destination::PrivacySettings),
        (Id::Advanced, Destination::AdvancedSettings),
        (Id::About, Destination::AboutSettings),
    ] {
        model.open(id);
        assert_eq!(
            model.pump(),
            [Command::Navigate {
                destination,
                single_top: false
            }]
        );
    }
    model.open(Id::Filter);
    model.answered(0, Answer::Done);
    assert_eq!(model.pump(), [] as [_; 0]);
    assert_eq!(model.saved(), Saved::Blank);
}

#[tokio::test(start_paused = true)]
async fn the_factory_builds_the_hub_and_each_page() {
    let host = Host::new();
    let config = Config {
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
    };
    host.lists.pages.expect();
    let (mut navigator, _) = Navigator::start(
        host.clone(),
        Box::new(Screens),
        host.take_events(),
        config,
        None,
        Intent::Main,
    )
    .unwrap();
    navigator.navigate(Target::Settings, false);
    let hub = navigator.view().stack[1].id;
    for (page, destination) in [
        (Id::Eh, Destination::EhSettings),
        (Id::Download, Destination::DownloadSettings),
        (Id::Privacy, Destination::PrivacySettings),
        (Id::Advanced, Destination::AdvancedSettings),
        (Id::About, Destination::AboutSettings),
    ] {
        navigator.navigate(Target::Settings, false);
        let hub = navigator.view().stack.last().unwrap().id;
        navigator
            .model_mut::<SettingsModel>(hub)
            .unwrap()
            .open(page);
        navigator.pump();
        let top = navigator.view().stack.last().unwrap().clone();
        assert_eq!(top.destination, destination);
        let found = match page {
            Id::Eh => navigator.model::<EhModel>(top.id).is_some(),
            Id::Download => navigator.model::<DownloadModel>(top.id).is_some(),
            Id::Privacy => navigator.model::<PrivacyModel>(top.id).is_some(),
            Id::Advanced => navigator.model::<AdvancedModel>(top.id).is_some(),
            _ => navigator.model::<AboutModel>(top.id).is_some(),
        };
        assert!(found, "{page:?}");
    }
    assert!(navigator.model::<SettingsModel>(hub).is_some());
    let saved = navigator.save();
    assert!(saved.entries.iter().all(|entry| matches!(
        entry.saved,
        None | Some(Saved::Blank | Saved::GalleryList(_))
    )));
}

#[test]
#[should_panic(expected = "no row")]
fn missing_settings_row_lookup_panics() {
    super::support::find(&[], Id::Eh);
}
