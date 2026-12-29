use std::fs::File;
use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_engine::Engine;
use ehviewer_http::{Config, MemoryJar, Route};
use ehviewer_net::gallery::GallerySite;
use ehviewer_reader::archive::{ArchiveFile, Opening};
use ehviewer_reader::decode::{
    Device, Error as DecodeError, PlatformDecoder, PlatformFormat, PlatformImage, PlatformRequest,
    Rendition,
};
use ehviewer_reader::picture::{Alpha, Content, Format, Frame, Renderer, Residency, Size};
use ehviewer_spider::storage::{DiskCache, HostDownloads};
use ehviewer_spider::{Gallery, Registry, Services};

use super::Loaders;
use crate::services::testing::closed_origin;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;

fn startup(directory: &std::path::Path) -> SharedPreferences {
    let settings = SharedPreferences::deferred(directory.join("settings.preferences_pb"));
    settings
        .change(|preferences| {
            preferences.set("preload_image_2".to_owned(), Value::Integer(7));
            preferences.set("hardware_bitmap_threshold".to_owned(), Value::Integer(4096));
            preferences.set("crop_borders".to_owned(), Value::Boolean(true));
        })
        .unwrap();
    settings
}

const DEVICE: Device = Device {
    sdk: 34,
    screen_width: 1080,
    screen_height: 2400,
};

/// A registry whose site requests reach a loopback port nobody listens on.
fn registry(directory: &std::path::Path) -> Arc<Registry> {
    let closed = closed_origin();
    let mut config = Config::new("140.0.0.0");
    for host in ["e-hentai.org", "exhentai.org"] {
        config.routes.push(Route {
            host: host.to_owned(),
            origin: closed.clone(),
        });
    }
    let engine = Engine::new(config, Arc::new(MemoryJar::new())).unwrap();
    let services = Services {
        engine,
        downloads: Arc::new(HostDownloads::new(directory)),
        image_cache: Arc::new(DiskCache::images(directory.join("images"), 640).unwrap()),
        info_cache: Arc::new(DiskCache::info(directory.join("info")).unwrap()),
    };
    Arc::new(Registry::new(
        services,
        ehviewer_spider::Config::new(GallerySite::Public).fixed(),
    ))
}

fn loaders(directory: &std::path::Path) -> Loaders {
    Loaders::new(
        registry(directory),
        startup(directory),
        DEVICE,
        (256 << 20, 4 << 30, false),
        None,
    )
}

fn gallery() -> Gallery {
    Gallery {
        summary: GalleryItemSummary {
            title: "gallery".to_owned(),
            ..GalleryItemSummary::sample(7)
        },
        tag_groups: None,
    }
}

#[test]
fn the_configuration_carries_the_reader_settings() {
    let directory = tempfile::tempdir().unwrap();
    let loaders = loaders(directory.path());
    let config = loaders.config();
    assert_eq!(config.prefetch_pages, 7);
    assert_eq!(config.start_page, 0);
    assert_eq!(config.gallery_id, None);
    assert_eq!(config.memory.cache_size, 64 << 20);
}

/// A renderer that takes nothing.
#[derive(Debug)]
struct Blank;

impl Renderer for Blank {
    fn upload(&self, _id: u64, _content: &Content) -> bool {
        false
    }

    fn discard(&self, _id: u64) {}
}

#[test]
fn the_renderer_set_last_reaches_the_next_loaders_of_every_clone() {
    let directory = tempfile::tempdir().unwrap();
    let loaders = loaders(directory.path());
    let clone = loaders.clone();
    assert!(clone.config().renderer.is_none());
    let renderer: Arc<dyn Renderer> = Arc::new(Blank);
    loaders.render_with(Arc::clone(&renderer));
    let set = clone
        .config()
        .renderer
        .expect("the clone shares the renderer");
    assert!(Arc::ptr_eq(&set, &renderer));
    assert!(!set.upload(1, &content()));
    set.discard(1);
}

fn content() -> Content {
    Content {
        width: 1,
        height: 1,
        layout: Size {
            width: 1,
            height: 1,
        },
        source: Size {
            width: 1,
            height: 1,
        },
        format: Format::Png,
        residency: Residency::Software,
        frames: vec![Frame {
            rgba: vec![0; 4],
            duration: Duration::ZERO,
        }],
        playback: None,
        plays: Some(1),
    }
}

#[test]
fn a_changed_preload_count_applies_to_the_next_loader() {
    let directory = tempfile::tempdir().unwrap();
    let settings = startup(directory.path());
    let loaders = Loaders::new(
        registry(directory.path()),
        settings.clone(),
        DEVICE,
        (256 << 20, 4 << 30, false),
        None,
    );
    assert_eq!(loaders.config().prefetch_pages, 7);
    settings
        .change(|preferences| preferences.set("preload_image_2".to_owned(), Value::Integer(2)))
        .unwrap();
    assert_eq!(loaders.config().prefetch_pages, 2);
}

#[test]
fn unreadable_settings_give_the_default_preload_count() {
    let directory = tempfile::tempdir().unwrap();
    let settings = startup(directory.path());
    let loaders = Loaders::new(
        registry(directory.path()),
        settings.clone(),
        DEVICE,
        (256 << 20, 4 << 30, false),
        None,
    );
    settings
        .change(|preferences| {
            preferences.set("preload_image_2".to_owned(), Value::Boolean(true));
        })
        .unwrap();
    assert_eq!(loaders.config().prefetch_pages, 5);
}

#[test]
fn a_low_ram_device_gets_no_memory_for_a_third_decode() {
    let directory = tempfile::tempdir().unwrap();
    let memory = |low_ram| {
        let loaders = Loaders::new(
            registry(directory.path()),
            startup(directory.path()),
            DEVICE,
            (256 << 20, 4 << 30, low_ram),
            None,
        );
        loaders.config().memory.third_decode_memory
    };
    assert_eq!((memory(false), memory(true)), (Some(512 << 20), None));
}

#[test]
fn an_unknown_memory_size_still_gives_a_cache() {
    let directory = tempfile::tempdir().unwrap();
    let loaders = Loaders::new(
        registry(directory.path()),
        startup(directory.path()),
        DEVICE,
        (0, 0, false),
        None,
    );
    assert_eq!(loaders.config().memory.cache_size, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gallery_that_cannot_be_reached_fails_to_open() {
    let directory = tempfile::tempdir().unwrap();
    let loaders = loaders(directory.path());
    let opened = tokio::time::timeout(Duration::from_mins(1), loaders.gallery(gallery(), 2))
        .await
        .unwrap();
    assert!(opened.is_err());
}

#[tokio::test]
async fn a_file_that_is_not_an_archive_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("notes.txt");
    std::fs::write(&path, b"not an archive").unwrap();
    let loaders = loaders(directory.path());
    let opened = loaders.archive(
        ArchiveFile {
            file: File::open(path).unwrap(),
            name: "notes.txt".to_owned(),
            gallery: None,
        },
        &[],
    );
    assert!(matches!(opened, Err(_) | Ok(Opening::PasswordRequired(_))));
}

#[test]
fn archive_loaders_spool_into_the_given_directory() {
    let directory = tempfile::tempdir().unwrap();
    let loaders = loaders(directory.path());
    assert_eq!(loaders.config().spool_directory, None);
    let cache = directory.path().join("cache");
    let spooling = loaders.spooling_into(cache.clone());
    assert_eq!(spooling.config().spool_directory, Some(cache));
}

#[tokio::test]
async fn a_downloaded_archive_opens_as_its_gallery() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("7.cbz");
    let mut writer = zip::ZipWriter::new(File::create(&path).unwrap());
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for page in ["10.png", "2.png", "1.png"] {
        writer.start_file(page, options).unwrap();
        std::io::Write::write_all(&mut writer, page.as_bytes()).unwrap();
    }
    writer.finish().unwrap();
    let opening = loaders(directory.path())
        .downloaded(
            File::open(&path).unwrap(),
            "7.cbz".to_owned(),
            &gallery().summary,
            2,
            &[],
        )
        .unwrap();
    let Opening::Ready(opened) = opening else {
        panic!("the archive has no password");
    };
    assert_eq!(opened.loader.title(), "gallery");
    assert_eq!(opened.loader.start_page(), 2);
    for (index, page) in ["10.png", "2.png", "1.png"].into_iter().enumerate() {
        let mut saved = Vec::new();
        assert!(opened.loader.save(index, &mut saved));
        assert_eq!(saved, page.as_bytes());
    }
    let progress = opened.loader.close().unwrap();
    assert_eq!((progress.gallery_id, progress.page), (7, 2));
}

/// A platform decoder that reads every file as one red pixel.
#[derive(Debug)]
struct RedPixel;

impl PlatformDecoder for RedPixel {
    fn decode(&self, _request: &PlatformRequest<'_>) -> Result<PlatformImage, DecodeError> {
        Ok(PlatformImage {
            width: 1,
            height: 1,
            source: Size {
                width: 1,
                height: 1,
            },
            rgba: vec![255, 0, 0, 255],
            alpha: Alpha::Premultiplied,
        })
    }
}

fn heic() -> Vec<u8> {
    let mut bytes = 16_u32.to_be_bytes().to_vec();
    bytes.extend_from_slice(b"ftypheic\0\0\0\0payload");
    bytes
}

#[test]
fn a_platform_decoder_reads_the_formats_the_reader_does_not() {
    let directory = tempfile::tempdir().unwrap();
    let without = loaders(directory.path())
        .config()
        .decoder
        .decode(heic(), Rendition::Full);
    assert!(matches!(
        without,
        Err(DecodeError::PlatformRequired(PlatformFormat::Heic))
    ));

    let with = Loaders::new(
        registry(directory.path()),
        startup(directory.path()),
        DEVICE,
        (256 << 20, 4 << 30, false),
        Some(Arc::new(RedPixel)),
    );
    assert!(
        with.config()
            .decoder
            .decode(heic(), Rendition::Full)
            .is_ok()
    );
}
