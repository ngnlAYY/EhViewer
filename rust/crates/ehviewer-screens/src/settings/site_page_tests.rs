use std::sync::Arc;

use ehviewer_domain::settings::catalog;
use ehviewer_locks::Locked;
use ehviewer_signin::web_page::{Area, Event};

use super::site_page::{Notice, SitePage, SitePageModel};
use super::support::context;
use crate::navigator::{Answer, Command, Model, Saved};
use crate::testing::{Host, Page, Surfaced};

const AREA: Area = Area {
    left: 0,
    top: 168,
    width: 1080,
    height: 1900,
};

fn page(host: &Host) -> &Page {
    host.page.as_ref().unwrap()
}

fn model(host: &Arc<Host>, which: SitePage) -> SitePageModel {
    SitePageModel::new(&context(host), which)
}

#[tokio::test(start_paused = true)]
async fn each_page_shows_the_url_of_the_selected_site() {
    for (site, which, url) in [
        (0, SitePage::MyTags, "https://e-hentai.org/mytags"),
        (1, SitePage::MyTags, "https://exhentai.org/mytags"),
        (0, SitePage::UserConfig, "https://e-hentai.org/uconfig.php"),
        (1, SitePage::UserConfig, "https://exhentai.org/uconfig.php"),
        (7, SitePage::UserConfig, "https://e-hentai.org/uconfig.php"),
    ] {
        let host = Host::with_page();
        host.configuration.put_number(catalog::GALLERY_SITE, site);
        let mut model = model(&host, which);
        assert!(!model.view().shown);
        model.place(AREA);
        assert!(model.view().shown);
        assert_eq!(
            page(&host).surfaced(),
            [Surfaced::Show(AREA, url.to_owned())]
        );
        assert_eq!(model.pump(), [] as [_; 0]);
        assert_eq!(model.saved(), Saved::Blank);
        model.answered(0, Answer::Done);
    }
}

#[tokio::test(start_paused = true)]
async fn the_page_reports_its_history_and_moves() {
    let host = Host::with_page();
    let mut model = model(&host, SitePage::MyTags);
    model.place(AREA);
    assert!(!model.back());
    assert!(!Model::handles_back(&model));

    page(&host).send(Event::Started {
        url: "https://e-hentai.org/mytags".to_owned(),
    });
    page(&host).send(Event::History { can_go_back: true });
    model.pump();
    let view = model.view();
    assert!(view.can_go_back);
    assert!(view.available);
    assert!(!view.can_apply);
    assert_eq!(view.notice, None);

    assert!(Model::handles_back(&model));
    assert!(Model::back(&mut model));
    let moved = Area {
        height: 1500,
        ..AREA
    };
    model.place(moved);
    assert_eq!(
        page(&host).surfaced()[1..],
        [Surfaced::GoBack, Surfaced::Place(moved)]
    );
    assert!(format!("{model:?}").contains("SitePageModel"));
}

#[tokio::test(start_paused = true)]
async fn the_tags_page_cannot_apply_and_leaves_without_flushing() {
    let host = Host::with_page();
    let mut model = model(&host, SitePage::MyTags);
    model.place(AREA);
    model.apply();
    assert_eq!(model.pump(), [] as [_; 0]);
    drop(model);
    assert_eq!(page(&host).cookies.locked().flushes, 0);
    assert_eq!(page(&host).surfaced().last(), Some(&Surfaced::Remove));
}

#[tokio::test(start_paused = true)]
async fn the_configuration_page_tips_applies_and_flushes_on_leaving() {
    let host = Host::with_page();
    let mut model = model(&host, SitePage::UserConfig);
    assert!(model.view().can_apply);
    assert_eq!(model.view().notice, Some(Notice::ApplyTip));
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
    model.place(AREA);

    model.apply();
    assert_eq!(model.pump(), [Command::Pop]);
    let loaded = page(&host).surfaced();
    assert!(matches!(
        loaded.last(),
        Some(Surfaced::Load(script)) if script.starts_with("javascript:") && script.contains("\"apply\"")
    ));
    drop(model);
    assert_eq!(page(&host).cookies.locked().flushes, 1);
    assert_eq!(page(&host).surfaced().last(), Some(&Surfaced::Remove));
}

#[tokio::test(start_paused = true)]
async fn a_gone_page_cannot_apply_or_go_back_until_it_starts_again() {
    let host = Host::with_page();
    let mut model = model(&host, SitePage::UserConfig);
    model.place(AREA);
    page(&host).send(Event::History { can_go_back: true });
    page(&host).send(Event::Gone);
    model.pump();
    assert!(!model.view().can_apply);
    assert!(!Model::handles_back(&model));
    assert!(!model.back());

    model.apply();
    assert_eq!(model.pump(), [] as [_; 0]);
    assert_eq!(
        page(&host).surfaced(),
        [Surfaced::Show(
            AREA,
            "https://e-hentai.org/uconfig.php".to_owned()
        )]
    );

    page(&host).send(Event::Started {
        url: "https://e-hentai.org/uconfig.php".to_owned(),
    });
    model.pump();
    assert!(model.view().can_apply);
    model.apply();
    assert_eq!(model.pump(), [Command::Pop]);
}

#[tokio::test(start_paused = true)]
async fn applying_before_the_page_shows_only_leaves() {
    let host = Host::with_page();
    let mut model = model(&host, SitePage::UserConfig);
    model.apply();
    assert_eq!(model.pump(), [Command::Pop]);
    drop(model);
    assert_eq!(page(&host).surfaced(), [] as [_; 0]);
    assert_eq!(page(&host).cookies.locked().flushes, 1);
}

#[tokio::test(start_paused = true)]
async fn a_platform_without_a_webview_leaves_at_once() {
    let host = Host::new();
    let mut model = model(&host, SitePage::UserConfig);
    assert_eq!(model.pump(), [Command::Pop]);
    model.place(AREA);
    model.apply();
    assert!(!model.back());
    assert!(!model.view().shown);
    assert!(!model.view().available);
}
