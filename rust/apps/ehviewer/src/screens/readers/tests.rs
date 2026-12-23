use std::io::Write as _;
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryDetailPage;
use ehviewer_domain::settings::catalog;
use ehviewer_effects::event::channel;
use ehviewer_effects::port::Effects;
use ehviewer_effects::recorder::Recorder;
use ehviewer_locks::Locked as _;
use ehviewer_net::gallery::detail;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_reader::loader::ReadProgress;
use ehviewer_screens::env::{Archive, Env, Readers};
use ehviewer_screens::reader::{Choice, Flag, Setting};
use ehviewer_spider::{Directory, ReadSeek};
use ehviewer_storage::downloads::{Download, DownloadInfo};
use ehviewer_storage::library::Gallery;
use tokio::runtime::Runtime;
use zip::write::SimpleFileOptions;
use zip::{AesMode, CompressionMethod, ZipWriter};

use super::downloaded::{archive_in, copy_out, save_password, saved_passwords};
use crate::services::testing::{Posted, Reply, Server, routes};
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
    rig_posting(None)
}

/// A rig whose event panes go to `notices`.
fn rig_posting(notices: Option<Arc<Posted>>) -> Rig {
    let runtime = Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|request| {
        let target = request.target.as_str();
        // The site has no gallery 1.
        if target.starts_with("/g/") && !target.starts_with("/g/1/") {
            Reply::ok(DETAIL)
        } else {
            Reply::status(404, "")
        }
    }));
    let root = tempfile::tempdir().unwrap();
    let mut services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&server.origin()))).unwrap();
    services.wait_for_background();
    services.notices = notices.map(|posted| posted as _);
    Rig {
        runtime,
        services: Arc::new(services),
        _server: server,
        root,
    }
}

impl Rig {
    /// The reader's side of the host over `effects`.
    fn viewers(&self, effects: Arc<dyn Effects>) -> super::Viewers {
        super::Viewers {
            data: Arc::clone(&self.services.data),
            notices: None,
            visits: self.services.visits.clone(),
            downloads: Arc::clone(&self.services.downloads),
            loaders: self.services.loaders.clone(),
            settings: self.services.settings.clone(),
            effects,
            locations: Arc::clone(&self.services.locations),
            clock: Arc::clone(&self.services.clock),
            handle: self.services.handle(),
            temp: None,
        }
    }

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
    rig.services.visits.record(info);
    rig.readers().save_progress(ReadProgress {
        gallery_id: gid,
        page: 6,
    });
    let data = Arc::clone(&rig.services.data);
    rig.runtime.block_on(async {
        for _ in 0..10_000 {
            if data.read_page(gid).unwrap() == 6 {
                return;
            }
            tokio::task::yield_now().await;
        }
        panic!("the progress was not stored");
    });
}

#[test]
fn a_gallery_the_site_lacks_does_not_open_and_a_known_one_opens_at_the_stored_page() {
    let rig = rig();
    let readers = rig.readers();
    let info = page().detail.gallery_info;
    let gid = info.gallery_id;
    let missing = rig
        .runtime
        .block_on(readers.open_gallery(1, info.token.clone(), 0));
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
        temp: Some(temp.path().join("temp")),
        ..rig.viewers(Arc::clone(&rig.services.effects))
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
        settings: ehviewer_preferences::shared::SharedPreferences::deferred(temp.path()),
        ..viewers
    };
    let _ = ehviewer_screens::env::Readers::settings(&without);
    assert_eq!(
        rig.runtime
            .block_on(without.provide_image(loader.clone(), 0)),
        None
    );
    loader.close();
}
fn row(gid: i64) -> DownloadInfo {
    DownloadInfo {
        gallery: Gallery {
            gid,
            token: "0123456789".to_owned(),
            title: Some("gallery".to_owned()),
            title_jpn: None,
            thumb_key: None,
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
        download: Download {
            gid,
            state: 3,
            legacy: 0,
            time: 1_700_000_000_000,
            label: None,
        },
    }
}

#[test]
fn a_downloaded_gallery_opens_through_the_archive_its_directory_holds() {
    let rig = rig();
    let readers = rig.readers();
    let info = page().detail.gallery_info;
    let gid = info.gallery_id;
    rig.services.data.cache_detail(page());
    rig.services.data.record_history(&info).unwrap();
    rig.services
        .downloads
        .library()
        .adopt_imported(Vec::new(), vec![row(gid)])
        .unwrap();

    // A listed download without an archive reads through the site.
    let directory = rig.services.default_downloads.join(format!("{gid}-Title"));
    std::fs::create_dir_all(&directory).unwrap();
    let opened = rig
        .runtime
        .block_on(readers.open_gallery(gid, info.token.clone(), 0))
        .expect("the gallery opens");
    assert_ne!(opened.loader.size(), 3);
    opened.loader.close();

    let archive = directory.join(format!("{gid}.cbz"));
    let mut writer = ZipWriter::new(std::fs::File::create(&archive).unwrap());
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for page in ["1.png", "2.png", "3.png"] {
        writer.start_file(page, options).unwrap();
        writer.write_all(b"pixels").unwrap();
    }
    writer.finish().unwrap();

    let opened = rig
        .runtime
        .block_on(readers.open_gallery(gid, info.token.clone(), 2))
        .expect("the archive opens");
    assert_eq!(opened.loader.size(), 3);
    assert_eq!(opened.loader.start_page(), 2);
    assert_eq!(opened.gallery.gallery_id, gid);
    let progress = opened.loader.close().expect("the archive reports progress");
    assert_eq!((progress.gallery_id, progress.page), (gid, 2));

    // A locked download cannot ask for a password.
    let mut writer = ZipWriter::new(std::fs::File::create(&archive).unwrap());
    let options = options.with_aes_encryption(AesMode::Aes256, "secret");
    writer.start_file("1.png", options).unwrap();
    writer.write_all(b"pixels").unwrap();
    writer.finish().unwrap();
    assert!(
        rig.runtime
            .block_on(readers.open_gallery(gid, info.token.clone(), 0))
            .is_err()
    );
    // One whose password was saved opens.
    save_password(&rig.services.settings, "secret");
    let opened = rig
        .runtime
        .block_on(readers.open_gallery(gid, info.token, 0))
        .expect("the saved password opens it");
    assert_eq!(opened.loader.size(), 1);
    opened.loader.close();
}

#[test]
fn a_gallery_only_the_database_knows_opens_from_its_row() {
    let rig = rig();
    let mut info = page().detail.gallery_info;
    info.gallery_id = 1;
    rig.services.data.record_history(&info).unwrap();
    // A process that started since knows the gallery from the database alone.
    let again = Services::start(&Desktop::new(rig.root.path())).unwrap();
    again.wait_for_background();
    assert!(again.data.listed(1).is_none());
    let opened = rig
        .runtime
        .block_on(again.readers().open_gallery(1, info.token.clone(), 0))
        .expect("the gallery opens");
    assert_eq!(opened.gallery.title, info.title);
    opened.loader.close();
}

#[test]
fn a_gallery_nothing_knows_is_read_from_the_site() {
    let posted = Arc::new(Posted::default());
    let rig = rig_posting(Some(Arc::clone(&posted)));
    let info = page().detail.gallery_info;
    let opened = rig
        .runtime
        .block_on(
            rig.readers()
                .open_gallery(info.gallery_id, info.token.clone(), 0),
        )
        .expect("the gallery opens");
    assert_eq!(opened.gallery.gallery_id, info.gallery_id);
    assert_eq!(*posted.0.locked(), [page().event_html.unwrap()]);
    opened.loader.close();
}

#[test]
fn an_archive_at_a_content_address_is_named_as_its_provider_names_it() {
    let rig = rig();
    let path = rig.archive("stored.cbz", None);
    let (sink, _events) = channel();
    let effects = Arc::new(Recorder::new(sink));
    effects.set_document_file(Some(path.into()));
    let viewers = rig.viewers(effects.clone());
    let title = || {
        let source = "content://documents/document/msf%3A1".to_owned();
        let Ok(Archive::Ready(loader)) = rig.runtime.block_on(viewers.open_archive(source)) else {
            panic!("the archive opens");
        };
        let title = loader.title().to_owned();
        loader.close();
        title
    };
    assert_eq!(title(), "msf%3A1");
    effects.set_display_name(Some("my book.cbz"));
    assert_eq!(title(), "my book");
}

/// A directory that only streams one file.
struct Streams;

impl Directory for Streams {
    fn names(&self) -> std::io::Result<Vec<String>> {
        Ok(vec!["1.cbz".to_owned()])
    }

    fn exists(&self, name: &str) -> std::io::Result<bool> {
        Ok(name == "1.cbz")
    }

    fn open(&self, _name: &str) -> std::io::Result<Box<dyn std::io::Read + Send>> {
        Ok(Box::new(std::io::Cursor::new(b"archive".to_vec())))
    }

    fn open_seekable(&self, _name: &str) -> std::io::Result<Box<dyn ReadSeek>> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    fn create(&self, _name: &str) -> std::io::Result<Box<dyn std::io::Write + Send>> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    fn rename(&self, _from: &str, _to: &str) -> std::io::Result<()> {
        Ok(())
    }

    fn delete(&self, _name: &str) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_streaming_directory_is_copied_to_an_unnamed_file() {
    let temp = tempfile::tempdir().unwrap();
    let mut copy = copy_out(&Streams, "1.cbz", Some(temp.path())).unwrap();
    let mut text = String::new();
    std::io::Read::read_to_string(&mut copy, &mut text).unwrap();
    assert_eq!(text, "archive");
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
    assert!(copy_out(&Streams, "1.cbz", None).is_err());
    let blocked = temp.path().join("file");
    std::fs::write(&blocked, b"").unwrap();
    assert!(copy_out(&Streams, "1.cbz", Some(&blocked)).is_err());
}

#[test]
fn the_archive_of_a_streaming_directory_is_copied_and_a_missing_one_is_none() {
    let temp = tempfile::tempdir().unwrap();
    let (mut file, name) = archive_in(&Streams, 1, Some(temp.path()))
        .unwrap()
        .expect("the archive is there");
    assert_eq!(name, "1.cbz");
    let mut text = String::new();
    std::io::Read::read_to_string(&mut file, &mut text).unwrap();
    assert_eq!(text, "archive");
    assert!(
        archive_in(&Streams, 2, Some(temp.path()))
            .unwrap()
            .is_none()
    );
    assert!(archive_in(&Streams, 1, None).is_err());
}

#[test]
fn unreadable_settings_hold_and_save_no_passwords() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.preferences_pb");
    std::fs::write(&path, b"not preferences").unwrap();
    let settings = SharedPreferences::deferred(path);
    assert_eq!(saved_passwords(&settings), Vec::<String>::new());
    save_password(&settings, "secret");
    assert_eq!(saved_passwords(&settings), Vec::<String>::new());
}

#[test]
fn an_accepted_password_is_saved_and_tried_first_on_the_next_open() {
    let rig = rig();
    let path = rig.archive("locked.cbz", Some("secret"));
    let readers = rig.readers();
    assert_eq!(
        saved_passwords(&rig.services.settings),
        Vec::<String>::new()
    );
    let Ok(Archive::Locked(prompt)) = rig.runtime.block_on(readers.open_archive(path.clone()))
    else {
        panic!("the archive asks for a password");
    };
    assert_eq!(
        rig.runtime
            .block_on(prompt.try_password("wrong".to_owned()))
            .ok(),
        Some(false)
    );
    assert_eq!(
        saved_passwords(&rig.services.settings),
        Vec::<String>::new()
    );
    assert_eq!(
        rig.runtime
            .block_on(prompt.try_password("secret".to_owned()))
            .ok(),
        Some(true)
    );
    assert_eq!(saved_passwords(&rig.services.settings), ["secret"]);

    let Ok(Archive::Ready(loader)) = rig.runtime.block_on(readers.open_archive(path)) else {
        panic!("the saved password opens the archive");
    };
    assert_eq!(loader.size(), 2);
    loader.close();

    save_password(&rig.services.settings, "secret");
    save_password(&rig.services.settings, "other");
    assert_eq!(saved_passwords(&rig.services.settings), ["secret", "other"]);
    rig.services
        .settings
        .change(|preferences| {
            preferences.set("archive_passwds".to_owned(), Value::Boolean(true));
        })
        .unwrap();
    assert_eq!(
        saved_passwords(&rig.services.settings),
        Vec::<String>::new()
    );
}

#[test]
fn unlock_open_now_save_progress_and_provide_image_work() {
    use crate::services::Host as _;
    let rig = rig();
    let path = rig.archive("locked2.cbz", Some("secret"));
    let readers = rig.readers();
    assert!(readers.now() > 0);
    let layout =
        crate::services::Layout::of(crate::services::Desktop::new(rig.root.path()).environment());
    std::fs::write(&layout.settings, b"corrupt-settings-pb").unwrap();
    let _ = readers.settings();
    let Ok(Archive::Locked(prompt)) = rig.runtime.block_on(readers.open_archive(path)) else {
        panic!("expected locked archive");
    };
    assert_eq!(
        rig.runtime
            .block_on(prompt.try_password("secret".to_owned()))
            .ok(),
        Some(true)
    );
    let loader = rig.runtime.block_on(prompt.open()).unwrap();
    assert!(
        rig.runtime
            .block_on(readers.provide_image(loader.clone(), 0))
            .is_some()
    );
    loader.close();
    readers.save_progress(ReadProgress {
        gallery_id: 999_999,
        page: 1,
    });

    // Open a downloaded gallery when neither detail cache nor history contains it.
    let dl_gid = 777_777;
    rig.services
        .downloads
        .library()
        .adopt_imported(Vec::new(), vec![row(dl_gid)])
        .unwrap();
    let dl_dir = rig
        .services
        .default_downloads
        .join(format!("{dl_gid}-Title"));
    std::fs::create_dir_all(&dl_dir).unwrap();
    let dl_cbz = dl_dir.join(format!("{dl_gid}.cbz"));
    let mut writer = ZipWriter::new(std::fs::File::create(&dl_cbz).unwrap());
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    writer.start_file("1.png", options).unwrap();
    writer.write_all(b"pixels").unwrap();
    writer.finish().unwrap();
    let opened = rig
        .runtime
        .block_on(readers.open_gallery(dl_gid, "0123456789".to_owned(), 0))
        .expect("download-only gallery opens");
    opened.loader.close();
}
