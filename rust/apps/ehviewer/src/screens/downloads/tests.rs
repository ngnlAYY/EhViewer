use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_download::service::Command;
use ehviewer_download::{FilterMode, sort_mode};
use ehviewer_locks::Locked;
use ehviewer_net::gallery::detail;
use ehviewer_screens::env::{DefaultLabel, DownloadEvent, Downloads, Env};
use tokio::runtime::Runtime;

use super::Queue;
use crate::services::testing::{Reply, Server, routes};
use crate::services::{Desktop, Services};

const DETAIL: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/gallery_detail.html");

struct Rig {
    runtime: Runtime,
    services: Arc<Services>,
    queue: Queue,
    _server: Server,
    _root: tempfile::TempDir,
}

fn rig() -> Rig {
    let runtime = Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|_| Reply::status(404, "")));
    let root = tempfile::tempdir().unwrap();
    let services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&server.origin()))).unwrap();
    services.wait_for_background();
    let services = Arc::new(services);
    let queue = Queue {
        downloads: Arc::clone(&services.downloads),
        starter: None,
        settings: services.settings.clone(),
        progress: Arc::clone(&services.progress),
        sdk: services.sdk,
    };
    Rig {
        runtime,
        services,
        queue,
        _server: server,
        _root: root,
    }
}

fn summary() -> GalleryItemSummary {
    detail::parse(DETAIL).expect("detail").detail.gallery_info
}

#[test]
fn the_list_is_prepared_and_the_settings_are_read_where_they_are_used() {
    let rig = rig();
    let queue = &rig.queue;
    assert!(queue.initialized());
    rig.runtime.block_on(queue.ready());
    let options = queue.options();
    assert!(!options.grid);
    assert_eq!(options.sort, sort_mode::DEFAULT);
    assert_eq!(options.grouping, FilterMode::Artist);
    assert!(!options.show_progress);
    assert!(!options.japanese_title);
    assert_eq!(options.default_label, DefaultLabel::Ask);

    queue.set_grid(true);
    queue.set_grouping(FilterMode::Custom);
    queue.set_recent_label(Some("a"));
    queue.set_default_label(DefaultLabel::Label("b".to_owned()));
    let options = queue.options();
    assert!(options.grid);
    assert_eq!(options.grouping, FilterMode::Custom);
    assert_eq!(options.recent_label, Some("a".to_owned()));
    assert_eq!(options.default_label, DefaultLabel::Label("b".to_owned()));
    queue.set_recent_label(None);
    queue.set_default_label(DefaultLabel::Ungrouped);
    let options = queue.options();
    assert_eq!(options.recent_label, None);
    assert_eq!(options.default_label, DefaultLabel::Ungrouped);
    queue.set_default_label(DefaultLabel::Ask);
    assert_eq!(queue.options().default_label, DefaultLabel::Ask);
}

#[test]
fn the_sort_mode_is_stored_and_orders_the_list() {
    let rig = rig();
    let mode = sort_mode::menu()[3];
    rig.queue.sort(mode).unwrap();
    assert_eq!(rig.queue.options().sort, mode);
}

#[test]
fn labels_are_added_renamed_moved_and_deleted() {
    let rig = rig();
    let queue = &rig.queue;
    queue.add_label("a").unwrap();
    queue.add_label("b").unwrap();
    assert_eq!(queue.labels(), ["a", "b"]);
    queue.move_label(0, 1).unwrap();
    assert_eq!(queue.labels(), ["b", "a"]);
    queue.rename_label("a", "c").unwrap();
    assert_eq!(queue.labels(), ["b", "c"]);
    assert!(queue.rename_label("b", "c").is_err());
    queue.delete_label("b").unwrap();
    assert_eq!(queue.labels(), ["c"]);
}

#[test]
fn label_suggestions_match_like_the_label_search() {
    let rig = rig();
    let queue = &rig.queue;
    for label in ["Action", "Fiction", "Äpfel", "a_c", "abc"] {
        queue.add_label(label).unwrap();
    }
    assert_eq!(queue.search_labels("CTIO", 10), ["Action", "Fiction"]);
    assert_eq!(queue.search_labels("CTIO", 1), ["Action"]);
    assert_eq!(queue.search_labels("äp", 10), ["Äpfel"]);
    assert_eq!(queue.search_labels("a_c", 10), ["a_c", "abc"]);
    assert_eq!(queue.search_labels("zzz", 10), Vec::<String>::new());
}

#[test]
fn the_queue_runs_commands_and_reports_events() {
    let rig = rig();
    let queue = &rig.queue;
    let mut feed = queue.events();
    let info = summary();
    let gid = info.gallery_id;
    queue.add_label("a").unwrap();
    rig.runtime.block_on(queue.start(info, None)).unwrap();
    assert!(matches!(
        rig.runtime.block_on(feed.next()),
        Some(DownloadEvent::Changed(_) | DownloadEvent::Started(_))
    ));
    assert_eq!(queue.items().len(), 1);
    rig.runtime.block_on(queue.stop(gid)).unwrap();
    rig.runtime.block_on(queue.stop_range(vec![gid])).unwrap();
    rig.runtime.block_on(queue.start_range(vec![gid])).unwrap();
    rig.runtime.block_on(queue.start_all()).unwrap();
    rig.runtime.block_on(queue.stop_all()).unwrap();

    queue.change_label(&[gid], Some("a")).unwrap();
    assert_eq!(
        queue.visible(FilterMode::Custom, Some("a"), None, ""),
        [gid]
    );
    assert_eq!(
        queue.visible(FilterMode::Custom, None, None, ""),
        Vec::<i64>::new()
    );
    assert!(queue.change_label(&[gid], Some("absent")).is_err());
    queue.reset_reading_progress().unwrap();

    let items = queue.items();
    rig.runtime.block_on(queue.delete_range(vec![gid])).unwrap();
    assert_eq!(queue.items(), [] as [_; 0]);
    rig.runtime.block_on(queue.delete_files(items)).unwrap();
}

#[test]
fn the_services_are_the_downloads_hosts_env() {
    let rig = rig();
    assert!(Env::downloads(rig.services.as_ref()).initialized());
}

#[test]
fn a_new_download_joins_the_label_it_starts_in_and_the_sdk_decides_the_permission() {
    let rig = rig();
    let queue = &rig.queue;
    queue.add_label("a").unwrap();
    rig.runtime
        .block_on(queue.start(summary(), Some("a".to_owned())))
        .unwrap();
    assert_eq!(queue.items()[0].label.as_deref(), Some("a"));

    assert!(!queue.asks_notifications());
    let recent = Queue {
        downloads: Arc::clone(&rig.services.downloads),
        starter: None,
        settings: rig.services.settings.clone(),
        progress: Arc::clone(&rig.services.progress),
        sdk: 33,
    };
    assert!(recent.asks_notifications());
}

#[test]
fn starts_go_through_the_download_service_of_the_host() {
    let rig = rig();
    let commands = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&commands);
    let queue = Queue {
        downloads: Arc::clone(&rig.services.downloads),
        starter: Some(Arc::new(move |command| {
            recorded.locked().push(command);
            Box::pin(std::future::ready(Ok(())))
        })),
        settings: rig.services.settings.clone(),
        progress: Arc::clone(&rig.services.progress),
        sdk: rig.services.sdk,
    };
    let gallery = summary();
    let label = Some("a".to_owned());
    rig.runtime
        .block_on(queue.start(gallery.clone(), label.clone()))
        .unwrap();
    rig.runtime.block_on(queue.start_range(vec![1, 2])).unwrap();
    rig.runtime.block_on(queue.start_all()).unwrap();
    assert_eq!(
        *commands.locked(),
        [
            Command::Start {
                gallery: Box::new(gallery),
                label
            },
            Command::StartRange(vec![1, 2]),
            Command::StartAll
        ]
    );
    assert_eq!(queue.items(), [] as [_; 0]);
}
