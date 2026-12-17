//! Archives and exports of downloads.

use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_domain::download::DownloadState;
use ehviewer_download::archive::{self, Context};
use ehviewer_download::{HostLocation, Location};
use ehviewer_preferences::preferences::Value;
use ehviewer_spider::Gallery;
use zip::ZipArchive;

use crate::rig::{Rig, ended, gallery};
use crate::server::Reply;
use crate::site::{GID, Site, image_bytes};

fn archiving() -> [(&'static str, Value); 1] {
    [("save_as_cbz", Value::Boolean(true))]
}

fn entries(bytes: Vec<u8>) -> Vec<(String, Vec<u8>)> {
    let mut zip = ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");
    (0..zip.len())
        .map(|index| {
            let mut file = zip.by_index(index).expect("entry");
            let mut body = Vec::new();
            file.read_to_end(&mut body).expect("read");
            (file.name().to_owned(), body)
        })
        .collect()
}

async fn cleaned(rig: &Rig) {
    let wait = async {
        while rig.dir(GID).join(".ehviewer").exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), wait)
        .await
        .expect("cleaned");
}

#[tokio::test]
async fn a_download_is_archived_and_its_pages_are_removed() {
    let rig = Rig::with(&Site::new(2), &archiving()).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Finished);
    rig.idle().await;
    cleaned(&rig).await;
    let names = std::fs::read_dir(rig.dir(GID))
        .expect("directory")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect::<std::collections::BTreeSet<_>>();
    assert!(names.contains("42.cbz"));
    assert!(!names.contains("00000001.jpg"));
    let entries = entries(std::fs::read(rig.dir(GID).join("42.cbz")).expect("archive"));
    let listed: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    assert!(listed.contains(&"ComicInfo.xml"));
    assert_eq!(listed.len(), 3);
    let first = entries
        .iter()
        .find(|(name, _)| name.ends_with("jpg"))
        .expect("page");
    assert_eq!(first.1, image_bytes(0));
}

#[tokio::test]
async fn an_archived_download_finishes_again_without_the_network() {
    let rig = Rig::with(&Site::new(2), &archiving()).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    cleaned(&rig).await;
    let before = rig.server.requests().len();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("again");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Finished);
    rig.idle().await;
    assert_eq!(rig.server.requests().len(), before);
}

#[tokio::test]
async fn a_failed_archive_fails_the_download() {
    let blocked = Arc::new(Mutex::new(None::<std::path::PathBuf>));
    let mut site = Site::new(1);
    let hook = Arc::clone(&blocked);
    site.image = Arc::new(move |index, _| {
        if let Some(directory) = hook.lock().expect("hook").as_ref() {
            std::fs::create_dir_all(directory.join("ComicInfo.xml")).expect("block");
        }
        Reply::ok(image_bytes(index))
    });
    let rig = Rig::with(&site, &archiving()).await;
    *blocked.lock().expect("hook") = Some(rig.dir(GID));
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 1), None)
        .await
        .expect("start");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Failed);
    rig.idle().await;
}

#[tokio::test]
async fn a_missing_directory_fails_archiving() {
    let remove_at = Arc::new(Mutex::new(None::<std::path::PathBuf>));
    let mut site = Site::new(1);
    let hook = Arc::clone(&remove_at);
    site.image = Arc::new(move |index, _| {
        if let Some(directory) = hook.lock().expect("hook").take() {
            let _ = std::fs::remove_dir_all(directory);
        }
        Reply::ok(image_bytes(index))
    });
    let rig = Rig::with(&site, &archiving()).await;
    *remove_at.lock().expect("hook") = Some(rig.dir(GID));
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 1), None)
        .await
        .expect("start");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Failed);
    rig.idle().await;
}

#[tokio::test]
async fn a_download_exports_as_cbz_with_and_without_an_archive() {
    let rig = Rig::new(&Site::new(2)).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    let location = HostLocation::new(rig.temp.path().join("download"));
    let directory = location
        .directory("42-Title", false)
        .expect("directory")
        .expect("exists");
    let engine = ehviewer_engine::Engine::new(
        ehviewer_http::Config::new("141.0.7390.122"),
        Arc::new(ehviewer_http::MemoryJar::new()),
    )
    .expect("engine");
    let context = Context {
        engine: &engine,
        site: ehviewer_net::gallery::GallerySite::Public,
        downloads: rig.library.as_ref(),
    };
    let mut subject = Gallery {
        summary: gallery(GID, 2),
        tag_groups: None,
    };
    let mut out = Vec::new();
    archive::export_as_cbz(context, directory.as_ref(), &mut subject, &mut out)
        .await
        .expect("export");
    let listed: Vec<String> = entries(out).into_iter().map(|(name, _)| name).collect();
    assert_eq!(listed.len(), 3);
}
