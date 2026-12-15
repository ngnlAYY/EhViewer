use std::io::Write as _;
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryDetailPage;
use ehviewer_domain::settings::catalog;
use ehviewer_net::gallery::detail;
use ehviewer_reader::loader::ReadProgress;
use ehviewer_screens::env::{Archive, Env, Readers};
use ehviewer_screens::reader::{Choice, Flag, Setting};
use tokio::runtime::Runtime;
use zip::write::SimpleFileOptions;
use zip::{AesMode, CompressionMethod, ZipWriter};

use crate::services::testing::{Reply, Server, routes};
use crate::services::{Desktop, Services};

const DETAIL: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/gallery_detail.html");

struct Rig {
    runtime: Runtime,
    services: Arc<Services>,
    _server: Server,
    root: tempfile::TempDir,
}

fn rig() -> Rig {
    let runtime = Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|target| {
        if target.starts_with("/g/") {
            Reply::ok(DETAIL)
        } else {
            Reply::status(404, "")
        }
    }));
    let root = tempfile::tempdir().unwrap();
    let services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&server.origin()))).unwrap();
    services.wait_for_background();
    Rig {
        runtime,
        services: Arc::new(services),
        _server: server,
        root,
    }
}

impl Rig {
    fn readers(&self) -> Arc<dyn Readers> {
        self.services.readers()
    }

    fn archive(&self, name: &str, password: Option<&str>) -> String {
        let path = self.root.path().join(name);
        let mut writer = ZipWriter::new(std::fs::File::create(&path).unwrap());
        let mut options =
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        if let Some(password) = password {
            options = options.with_aes_encryption(AesMode::Aes256, password);
        }
        for page in ["1.png", "2.png"] {
            writer.start_file(page, options).unwrap();
            writer.write_all(b"pixels").unwrap();
        }
        writer.finish().unwrap();
        path.display().to_string()
    }
}

fn page() -> GalleryDetailPage {
    detail::parse(DETAIL).expect("detail")
}

#[test]
fn the_settings_read_as_their_defaults_and_keep_what_is_stored() {
    let rig = rig();
    let readers = rig.readers();
    let defaults = readers.settings();
    assert!(defaults.flag(Flag::ShowSeekbar));
    assert_eq!(defaults.choice(Choice::ReaderTheme), 1);

    readers.store(Setting::Flag(Flag::ShowSeekbar, false));
    readers.store(Setting::Choice(Choice::ReaderTheme, 2));
    let stored = readers.settings();
    assert!(!stored.flag(Flag::ShowSeekbar));
    assert_eq!(stored.choice(Choice::ReaderTheme), 2);
    assert_eq!(
        catalog::SHOW_READER_SEEKBAR.key,
        Flag::ShowSeekbar.entry().key
    );
}

#[test]
fn the_platform_follows_the_device() {
    let rig = rig();
    let platform = rig.readers().platform();
    assert!(!platform.scoped_storage);
    assert!(platform.announces_copy);
    assert!(rig.readers().now() > 0);
}

#[test]
fn the_progress_of_a_closed_reader_is_stored_in_the_background() {
    let rig = rig();
    let info = page().detail.gallery_info;
    let gid = info.gallery_id;
    rig.services.data.record_history(&info).unwrap();
    rig.readers().save_progress(ReadProgress {
        gallery_id: gid,
        page: 6,
    });
    let data = Arc::clone(&rig.services.data);
    rig.runtime.block_on(async {
        for _ in 0..200 {
            if data.read_page(gid).unwrap() == 6 {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        panic!("the progress was not stored");
    });
}

#[test]
fn a_gallery_without_its_page_does_not_open_and_one_with_it_opens_at_the_stored_page() {
    let rig = rig();
    let readers = rig.readers();
    let info = page().detail.gallery_info;
    let gid = info.gallery_id;
    let missing = rig
        .runtime
        .block_on(readers.open_gallery(gid, info.token.clone(), 0));
    assert!(missing.is_err());

    rig.services.data.cache_detail(page());
    rig.services.data.record_history(&info).unwrap();
    rig.services.data.put_read_page(gid, 1).unwrap();
    let opened = rig
        .runtime
        .block_on(readers.open_gallery(gid, info.token.clone(), -1))
        .expect("the gallery opens");
    assert_eq!(opened.gallery.gallery_id, gid);
    assert_eq!(opened.loader.start_page(), 1);
    opened.loader.close();

    let opened = rig
        .runtime
        .block_on(readers.open_gallery(gid, info.token, 0))
        .expect("the gallery opens");
    assert_eq!(opened.loader.start_page(), 0);
    opened.loader.close();
}

#[test]
fn an_archive_opens_from_its_path() {
    let rig = rig();
    let path = rig.archive("book.cbz", None);
    let readers = rig.readers();
    let Ok(Archive::Ready(loader)) = rig.runtime.block_on(readers.open_archive(path)) else {
        panic!("the archive opens");
    };
    assert_eq!(loader.size(), 2);
    assert_eq!(loader.title(), "book");
    loader.close();

    assert!(
        rig.runtime
            .block_on(readers.open_archive("/missing/book.cbz".to_owned()))
            .is_err()
    );
    assert!(
        rig.runtime
            .block_on(readers.open_archive("content://documents/1".to_owned()))
            .is_err()
    );
}

#[test]
fn a_locked_archive_takes_passwords_until_one_is_right() {
    let rig = rig();
    let path = rig.archive("locked.cbz", Some("secret"));
    let readers = rig.readers();
    let Ok(Archive::Locked(prompt)) = rig.runtime.block_on(readers.open_archive(path)) else {
        panic!("the archive asks for a password");
    };
    assert_eq!(
        rig.runtime
            .block_on(prompt.try_password("wrong".to_owned()))
            .ok(),
        Some(false)
    );
    assert!(
        rig.runtime
            .block_on(prompt.try_password("nul\0".to_owned()))
            .is_err()
    );
    assert_eq!(
        rig.runtime
            .block_on(prompt.try_password("secret".to_owned()))
            .ok(),
        Some(true)
    );
    let loader = rig.runtime.block_on(prompt.open()).expect("it opens");
    assert_eq!(loader.size(), 2);
    loader.close();
    assert!(rig.runtime.block_on(prompt.open()).is_err());
    assert!(
        rig.runtime
            .block_on(prompt.try_password("secret".to_owned()))
            .is_err()
    );
}

#[test]
fn a_page_is_copied_to_the_shared_temporary_directory() {
    let rig = rig();
    let path = rig.archive("pages.cbz", None);
    let Ok(Archive::Ready(loader)) = rig.runtime.block_on(rig.readers().open_archive(path)) else {
        panic!("the archive opens");
    };
    let temp = tempfile::tempdir().unwrap();
    let viewers = super::Viewers {
        data: Arc::clone(&rig.services.data),
        loaders: rig.services.loaders.clone(),
        settings: rig.services.settings.clone(),
        effects: Arc::clone(&rig.services.effects),
        clock: Arc::clone(&rig.services.clock),
        handle: rig.services.handle(),
        temp: Some(temp.path().join("temp")),
    };
    let uri = rig
        .runtime
        .block_on(viewers.provide_image(loader.clone(), 1))
        .expect("the page is copied");
    assert!(uri.as_str().starts_with("file://"));
    assert!(uri.as_str().ends_with("pages%20-%202.png"));
    assert_eq!(
        std::fs::read(temp.path().join("temp").join("pages - 2.png")).unwrap(),
        b"pixels"
    );
    assert_eq!(
        rig.runtime
            .block_on(viewers.provide_image(loader.clone(), 9)),
        None
    );

    let without = super::Viewers {
        temp: None,
        ..viewers
    };
    assert_eq!(
        rig.runtime
            .block_on(without.provide_image(loader.clone(), 0)),
        None
    );
    loader.close();
}
