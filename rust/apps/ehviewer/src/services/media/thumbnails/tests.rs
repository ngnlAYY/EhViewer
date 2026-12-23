use std::fs;
use std::path::Path;

use ehviewer_preferences::preferences::Value;
use ehviewer_storage::downloads::{Download as Row, DownloadInfo};
use ehviewer_storage::library::Gallery;
use ehviewer_thumbnail::request::Download;

use super::Galleries;
use crate::services::testing::{Reply, Server, closed_origin, routes};
use crate::services::{Desktop, Host, Services};

const PAGE: &[u8] = include_bytes!("../../../../../../test_data/reader/page.png");

fn row(gid: i64, thumb_key: Option<&str>) -> DownloadInfo {
    DownloadInfo {
        gallery: Gallery {
            gid,
            token: "0123456789".to_owned(),
            title: Some(format!("gallery {gid}")),
            title_jpn: None,
            thumb_key: thumb_key.map(str::to_owned),
            category: 2,
            posted: None,
            uploader: None,
            rating: 4.5,
            simple_tags: None,
            pages: 12,
            simple_language: None,
            favorite_slot: -2,
        },
        dirname: Some(format!("{gid}-Title")),
        artists: Vec::new(),
        download: Row {
            gid,
            state: 3,
            legacy: 0,
            time: 1_700_000_000_000,
            label: None,
        },
    }
}

fn start(root: &Path, origin: &str) -> Services {
    let services = Services::start(&Desktop::new(root).with_routes(routes(origin))).unwrap();
    services.wait_for_background();
    services
}

fn downloads(root: &Path) -> std::path::PathBuf {
    Desktop::new(root).environment().downloads.clone()
}

fn adopt(services: &Services, thumb_key: Option<&str>) {
    services
        .downloads
        .library()
        .adopt_imported(Vec::new(), vec![row(7, thumb_key)])
        .unwrap();
}

#[test]
fn a_cover_of_a_gallery_without_a_download_has_none() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path(), &closed_origin());
    let request = services.images.cover("ab/cd/page.png", 7, false);
    assert_eq!(request.download, None);
    assert_eq!(request.url, "https://ehgt.org/ab/cd/page.png");
    assert_eq!(request.disk_key.as_deref(), Some("ab/cd/page.png"));
}

#[test]
fn a_cover_of_a_downloaded_gallery_carries_its_download() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path(), &closed_origin());
    adopt(&services, Some("old/key.png"));
    let request = services.images.cover("ab/cd/page.png", 7, true);
    assert_eq!(
        request.download,
        Some(Download {
            gid: 7,
            dirname: Some("7-Title".to_owned()),
            stored_key: Some("old/key.png".to_owned()),
            first_page: false,
        })
    );
    assert!(request.url.starts_with("https://s.exhentai.org/"));
}

#[test]
fn a_local_cover_key_marks_the_first_page_fallback() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path(), &closed_origin());
    adopt(&services, Some("local-7.jpg"));
    let request = services.images.cover("local-7.jpg", 7, false);
    assert_eq!(
        request.download,
        Some(Download {
            gid: 7,
            dirname: Some("7-Title".to_owned()),
            stored_key: Some("local-7.jpg".to_owned()),
            first_page: true,
        })
    );
}

#[test]
fn the_download_directories_are_those_of_the_library() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path(), &closed_origin());
    adopt(&services, None);
    let galleries = super::Downloaded {
        library: std::sync::Arc::clone(services.downloads.library()),
    };
    assert!(galleries.directory("7-Title").unwrap().is_none());
    fs::create_dir_all(downloads(root.path()).join("7-Title")).unwrap();
    assert!(galleries.directory("7-Title").unwrap().is_some());
    galleries.record_thumb_key(7, "ab/cd/page.png").unwrap();
    assert_eq!(
        services
            .downloads
            .library()
            .item(7)
            .unwrap()
            .gallery
            .thumb_key
            .as_deref(),
        Some("ab/cd/page.png")
    );
    assert!(galleries.record_thumb_key(8, "x.png").is_err());
}

#[test]
fn a_cover_is_loaded_over_the_site_and_kept_in_the_download_directory() {
    let root = tempfile::tempdir().unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|request| {
        let target = request.target.as_str();
        if target == "/t/ab/cd/page.png" {
            Reply::ok(PAGE)
        } else {
            Reply::status(404, "")
        }
    }));
    let services = start(root.path(), &server.origin());
    adopt(&services, None);
    let directory = downloads(root.path()).join("7-Title");
    fs::create_dir_all(&directory).unwrap();

    let request = services.images.cover("ab/cd/page.png", 7, true);
    let loaded = services
        .handle()
        .block_on(services.images.loader().load(&request))
        .unwrap();
    let image = loaded.unwrap();
    assert_eq!((image.size().width, image.size().height), (32, 48));
    assert_eq!(fs::read(directory.join("thumb.png")).unwrap(), PAGE);
    assert_eq!(
        services
            .downloads
            .library()
            .item(7)
            .unwrap()
            .gallery
            .thumb_key
            .as_deref(),
        Some("ab/cd/page.png")
    );
}

#[test]
fn an_avatar_that_is_gone_refreshes_the_profile() {
    const PROFILE: &str =
        include_str!("../../../../../../crates/ehviewer-net/test_data/auth/profile.html");
    const PROFILE_URL: &str = include_str!("../../../../../../test_data/profile_url.html");
    const OLD: &str = "https://forums.e-hentai.org/old-avatar.png";
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|request| match request.target.as_str() {
        "/" => Reply::ok(PROFILE_URL),
        "/index.php?showuser=6" => Reply::ok(PROFILE),
        _ => Reply::status(404, ""),
    }));
    let root = tempfile::tempdir().unwrap();
    let desktop = Desktop::new(root.path()).with_routes(routes(&server.origin()));
    let services = Services::start(&desktop).unwrap();
    services.wait_for_background();
    services
        .settings
        .change(|preferences| {
            preferences.set("has_signed_in".to_owned(), Value::Boolean(true));
            preferences.set("avatar".to_owned(), Value::String(OLD.to_owned()));
        })
        .unwrap();
    let profiles = || server.hits("/index.php");

    let elsewhere = "https://forums.e-hentai.org/other.png".to_owned();
    assert!(
        services
            .handle()
            .block_on(services.picture(elsewhere))
            .is_err()
    );
    assert_eq!(profiles(), 0);

    let gone = services.handle().block_on(services.picture(OLD.to_owned()));

    assert!(gone.is_err());
    assert_eq!(profiles(), 1);
    let stored = services.settings.with(Clone::clone).unwrap();
    assert_ne!(stored.get("avatar"), Some(&Value::String(OLD.to_owned())));
}
