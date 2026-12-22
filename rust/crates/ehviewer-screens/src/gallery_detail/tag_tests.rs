use ehviewer_domain::contracts::{GalleryTag, GalleryTagGroup, GalleryTagPower, GalleryTagVote};
use ehviewer_effects::request::Request as Platform;

use super::tests::{fetched, loaded, model, pumped};
use super::{Dialog, Notice};
use crate::env::Details as _;
use crate::env::Failure;
use crate::navigator::{Command, Model as _};
use crate::testing::Host;

fn list(mode: i32, keyword: &str) -> Command {
    Command::Navigate {
        destination: super::list(mode, -1, Some(keyword.to_owned())),
        single_top: false,
    }
}

fn group(namespace: &str, text: &str) -> GalleryTagGroup {
    GalleryTagGroup {
        namespace: namespace.to_owned(),
        tags: vec![GalleryTag {
            text: text.to_owned(),
            power: GalleryTagPower::Solid,
            vote: GalleryTagVote::None,
        }],
    }
}

/// A screen whose page has the title, the tag groups and the uploader.
async fn titled(
    host: &std::sync::Arc<Host>,
    title: &str,
    groups: Vec<GalleryTagGroup>,
    uploader: Option<&str>,
) -> super::GalleryDetailModel {
    let answer = host.details.fetches.expect();
    let mut model = model(host);
    let mut page = fetched();
    let edited = std::sync::Arc::make_mut(&mut page.page);
    edited.detail.gallery_info.title = title.to_owned();
    edited.detail.gallery_info.uploader = uploader.map(str::to_owned);
    edited.tag_groups = groups;
    answer.send(Ok(page)).unwrap();
    pumped(&mut model).await;
    model
}

#[tokio::test(start_paused = true)]
async fn the_page_and_the_translation_are_readable() {
    let host = Host::new();
    let _answer = host.details.fetches.expect();
    let waiting = model(&host);
    assert!(waiting.detail().is_none());
    let model = loaded(&host).await;
    assert_eq!(model.detail().map(|detail| detail.api_uid), Some(7));
    assert_eq!(model.translate_tag("female:glasses"), None);
    *host.lists.translation.lock().unwrap() = Some(("female".to_owned(), "glasses".to_owned()));
    assert_eq!(
        model.translate_tag("female:glasses"),
        Some(("female".to_owned(), "glasses".to_owned()))
    );
}

#[tokio::test(start_paused = true)]
async fn the_definition_opens_the_wiki_page_of_the_tag() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    model.tag_definition("female:big breasts");
    let commands = model.pump();
    assert!(matches!(
        &commands[..],
        [Command::Platform { request: Platform::OpenUrl(url), .. }]
            if url == "https://ehwiki.org/wiki/big_breasts"
    ));
}

#[tokio::test(start_paused = true)]
async fn the_tag_is_blocked_once_confirmed() {
    let host = Host::new();
    let _answer = host.details.fetches.expect();
    let mut waiting = model(&host);
    waiting.block_tag("female:glasses");
    assert_eq!(waiting.view().dialog, None);

    let mut model = loaded(&host).await;
    model.block_tag("female:glasses");
    assert_eq!(
        model.view().dialog,
        Some(Dialog::FilterTag {
            tag: "female:glasses".to_owned()
        })
    );
    model.dismiss_dialog();
    assert!(host.details.tag_filters.lock().unwrap().is_empty());

    model.block_tag("female:glasses");
    model.confirm();
    assert_eq!(
        *host.details.tag_filters.lock().unwrap(),
        ["female:glasses"]
    );
    assert_eq!(model.view().notice, Some(Notice::FilterAdded));

    model.dismiss_notice();
    *host.details.filter_failure.lock().unwrap() = Some(Failure::new("disk"));
    model.block_tag("male:x");
    model.confirm();
    assert_eq!(host.details.tag_filters.lock().unwrap().len(), 2);
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn similar_searches_the_words_of_the_title_first() {
    let host = Host::new();
    let mut model = titled(
        &host,
        "[Group] Words | Translation",
        vec![group("artist", "someone")],
        Some("up"),
    )
    .await;
    model.similar();
    assert_eq!(model.pump(), [list(0, "\"Words\"")]);
}

#[tokio::test(start_paused = true)]
async fn similar_falls_back_to_the_artist_then_the_uploader() {
    let host = Host::new();
    let mut searched = titled(
        &host,
        "[Group]",
        vec![group("cosplayer", "cos")],
        Some("up"),
    )
    .await;
    searched.similar();
    assert_eq!(searched.pump(), [list(2, "cosplayer:cos")]);

    let host = Host::new();
    let mut searched = titled(&host, "[Group]", vec![group("female", "x")], Some("up")).await;
    searched.similar();
    assert_eq!(searched.pump(), [list(1, "up")]);

    let host = Host::new();
    let mut bare = titled(&host, "[Group]", Vec::new(), None).await;
    bare.similar();
    assert_eq!(bare.pump(), [] as [_; 0]);

    let host = Host::new();
    let _answer = host.details.fetches.expect();
    let mut waiting = super::tests::model(&host);
    waiting.similar();
    assert_eq!(waiting.pump(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn the_facts_of_the_sheet_come_from_the_screen() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    assert_eq!(model.url(), host.details.url(5, "token5"));
    assert_eq!(
        model.torrent_url(),
        "https://e-hentai.org/gallerytorrents.php?gid=5&t=token5"
    );
    assert!(!model.japanese_title());
    model.copy_link("https://example.org/");
    assert_eq!(
        *host.details.links.lock().unwrap(),
        ["https://example.org/"]
    );
    model.copy_text("42");
    let commands = model.pump();
    assert!(matches!(
        &commands[..],
        [
            Command::Platform { request: Platform::CopyText { text: link, sensitive: false }, .. },
            Command::Platform { request: Platform::CopyText { text, sensitive: false }, .. },
        ] if link == "https://example.org/" && text == "42"
    ));
}

#[tokio::test(start_paused = true)]
async fn a_preview_opens_the_reader_at_its_position() {
    let host = Host::new();
    let _answer = host.details.fetches.expect();
    let mut waiting = super::tests::model(&host);
    waiting.open_page(2);
    assert_eq!(waiting.pump(), [] as [_; 0]);

    let mut model = loaded(&host).await;
    model.open_page(3);
    assert_eq!(
        model.pump(),
        [super::open_reader(&crate::testing::gallery(5), 3)]
    );
}
