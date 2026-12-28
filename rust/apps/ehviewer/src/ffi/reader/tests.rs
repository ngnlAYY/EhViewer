use ehviewer_screen_rules::shell::intent::{Intent, Uri};
use std::io::Write as _;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ehviewer_i18n::{Catalog, Locale};
use zip::write::SimpleFileOptions;
use zip::{AesMode, CompressionMethod, ZipWriter};

use super::{
    NavZone, OverlayBlend, PageRenderer, PageSize, PageState, PagerLayout, Platform, Reader,
    ReaderBody, ReaderChoice, ReaderDialog, ReaderDoubleTap, ReaderFlag, ReaderKey, ReaderMode,
    ReaderMove, ReaderSettingsPage, ReaderSnapshot, ReadingSnapshot, SharperSink,
};
use crate::ffi::images::{PixelBuffer, PixelSink};
use crate::ffi::launch;
use crate::ffi::tests::deliver;
use crate::ffi::tests::{FACTS, Notice, PATIENCE, signed_in, started, until};
use crate::ffi::{Destination, Phase, Shell};
use crate::services::Services;
use crate::services::testing::{closed_origin, start_at};

const PAGE: &[u8] = include_bytes!("../../../../../test_data/reader/page.png");

struct Rig {
    shell: Arc<Shell>,
    notices: Receiver<Notice>,
    files: tempfile::TempDir,
    _root: tempfile::TempDir,
}

fn rig() -> Rig {
    rig_over(|_| ())
}

/// A rig whose services `setup` prepares before the shell starts.
fn rig_over(setup: impl FnOnce(&Services)) -> Rig {
    let root = tempfile::tempdir().unwrap();
    let services = start_at(root.path(), &closed_origin()).unwrap();
    signed_in(&services);
    setup(&services);
    let services = Arc::new(services);
    let (shell, notices) = started(&[], move || launch::begin(&services, FACTS, None));
    Rig {
        shell,
        notices,
        files: tempfile::tempdir().unwrap(),
        _root: root,
    }
}

impl Rig {
    /// A comic archive of `pages` pages, locked with `password` when given.
    fn archive(&self, name: &str, pages: usize, password: Option<&str>) -> String {
        let path = self.files.path().join(name);
        let mut zip = ZipWriter::new(std::fs::File::create(&path).unwrap());
        let mut options =
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        if let Some(password) = password {
            options = options.with_aes_encryption(AesMode::Aes256, password);
        }
        for page in 1..=pages {
            zip.start_file(format!("{page}.png"), options).unwrap();
            zip.write_all(PAGE).unwrap();
        }
        zip.finish().unwrap();
        path.to_str().unwrap().to_owned()
    }

    /// Opens the archive at `path` in the reader and returns its handle.
    fn read(&self, path: &str) -> Arc<Reader> {
        until(&self.shell, &self.notices, |snapshot| {
            snapshot.phase == Phase::Ready && !snapshot.stack.is_empty()
        });
        deliver(
            &self.shell,
            Intent::View(Uri::File {
                path: path.to_owned(),
            }),
        );
        let snapshot = self.shell.snapshot();
        let top = snapshot.stack.last().unwrap();
        assert_eq!(
            top.destination,
            Destination::ReaderArchive {
                source: path.to_owned()
            }
        );
        Reader::open(&self.shell, top.id)
    }

    /// Waits for the reader's snapshot to satisfy `done`.
    fn shown(&self, reader: &Reader, done: impl Fn(&ReaderSnapshot) -> bool) -> ReaderSnapshot {
        loop {
            if let Some(snapshot) = reader.snapshot(0)
                && done(&snapshot)
            {
                return snapshot;
            }
            self.notices.recv_timeout(PATIENCE).unwrap();
        }
    }

    fn reading(&self, reader: &Reader) -> ReadingSnapshot {
        let snapshot = self.shown(reader, |snapshot| {
            matches!(snapshot.body, ReaderBody::Reading { .. })
        });
        let ReaderBody::Reading { reading } = snapshot.body else {
            unreachable!("the body was checked");
        };
        reading
    }
}

#[derive(Clone, Default)]
struct Lent(Arc<Mutex<Option<PixelBuffer>>>);

impl PixelSink for Lent {
    fn pixels(&self, pixels: PixelBuffer) {
        assert_ne!(pixels.address, 0);
        *self.0.lock().unwrap() = Some(pixels);
    }
}

fn page_pixels(reader: &Reader, index: u32, image: u64) -> Option<PixelBuffer> {
    let lent = Lent::default();
    let answered = reader.page_pixels(index, image, Box::new(lent.clone()));
    let pixels = *lent.0.lock().unwrap();
    assert_eq!(answered, pixels.is_some());
    pixels
}

fn page_frame(reader: &Reader, index: u32, image: u64, frame: u32) -> Option<PixelBuffer> {
    let lent = Lent::default();
    let answered = reader.page_frame(index, image, frame, Box::new(lent.clone()));
    let pixels = *lent.0.lock().unwrap();
    assert_eq!(answered, pixels.is_some());
    pixels
}

fn opened(rig: &Rig, pages: usize) -> Arc<Reader> {
    let path = rig.archive("comic.cbz", pages, None);
    let reader = rig.read(&path);
    rig.reading(&reader);
    reader
}

#[test]
fn an_archive_opens_with_its_pages_and_the_slider_on_the_first() {
    let rig = rig();
    let reader = opened(&rig, 3);
    let reading = rig.reading(&reader);
    assert_eq!(reading.pages.len(), 3);
    assert_eq!(reading.slider, 1);
    assert_eq!(reading.mode, ReaderMode::RightToLeft);
    assert!(!reading.bars);
    assert!(reading.page_number && reading.seekbar);
    assert_ne!(reading.regions, [] as [_; 0]);
    assert!(reading.title.contains("comic"));
    assert!(reading.pages.iter().all(|page| matches!(
        page.state,
        PageState::Wait | PageState::Loading { .. } | PageState::Ready { .. }
    )));
}

#[test]
fn a_snapshot_carries_only_the_pages_that_changed_since_the_held_ones() {
    let rig = rig();
    let reader = opened(&rig, 3);
    let first = rig.reading(&reader);
    assert_eq!(first.patch.at, None);
    assert_eq!((first.patch.total, first.pages.len()), (3, 3));
    let mut pages = first.pages;
    let mut revision = first.patch.revision;
    reader.page_visible(1);
    loop {
        let ReaderBody::Reading { reading } = reader.snapshot(revision).unwrap().body else {
            panic!("the pages show");
        };
        revision = reading.patch.revision;
        let at = reading.patch.at.expect("the list stays the same list");
        assert_eq!(at.len(), reading.pages.len());
        for (index, page) in at.into_iter().zip(reading.pages) {
            assert_eq!(page.index, index);
            pages[index as usize] = page;
        }
        if pages == rig.reading(&reader).pages
            && pages
                .iter()
                .any(|page| matches!(page.state, PageState::Ready { .. }))
        {
            break;
        }
        rig.notices.recv_timeout(PATIENCE).unwrap();
    }
}

#[test]
fn a_change_of_the_pages_leaves_the_shell_snapshot_as_it_was() {
    let rig = rig();
    let reader = opened(&rig, 3);
    let shell = rig.shell.snapshot();
    reader.page_shown(1);
    assert_eq!(rig.reading(&reader).slider, 2);
    assert_eq!(rig.shell.snapshot(), shell);
}

#[test]
fn a_visible_page_loads_and_its_pixels_are_handed_over_until_released() {
    let rig = rig();
    let reader = opened(&rig, 3);
    reader.page_shown(1);
    reader.page_visible(1);
    let pixels = loop {
        let state = rig.reading(&reader).pages.swap_remove(1).state;
        if let PageState::Ready { image, .. } = &state
            && reader.pin_image(1, *image)
            && let Some(pixels) = page_pixels(&reader, 1, *image)
        {
            break pixels;
        }
        // Like the viewer, ask again for a page the cache evicted before it was pinned.
        if state == PageState::Wait {
            reader.page_visible(1);
        }
        rig.notices.recv_timeout(PATIENCE).unwrap();
    };
    assert!(pixels.width > 0 && pixels.height > 0);
    let reading = rig.reading(&reader);
    let PageState::Ready { image, .. } = reading.pages[1].state else {
        panic!("the page is ready: {:?}", reading.pages[1].state);
    };
    let size = Some(PageSize {
        width: pixels.width,
        height: pixels.height,
    });
    assert_eq!(reading.pages[1].size, size);
    assert_eq!(reading.pages[2].size, size, "a page never decoded");
    assert!(!reader.pin_image(1, image + 1));
    assert!(page_pixels(&reader, 1, image).is_some());
    assert!(page_pixels(&reader, 1, image + 1).is_none());
    assert!(reader.pin_image(1, image));
    assert!(!reader.pin_image(99, image));
    assert!(page_pixels(&reader, 99, image).is_none());
    reader.image_released(1, image);
    reader.image_released(99, image);
    reader.page_released(1);
    reader.page_released(99);
    assert_eq!(rig.reading(&reader).pages[1].size, size);
}

/// The images a platform that takes every page holds, with their sizes.
#[derive(Clone, Default)]
struct Held(Arc<Mutex<Vec<(u64, u32, u32)>>>);

impl PageRenderer for Held {
    fn upload(
        &self,
        image: u64,
        width: u32,
        height: u32,
        _: PageSize,
        address: u64,
        _: bool,
    ) -> bool {
        assert_ne!(address, 0);
        self.0.lock().unwrap().push((image, width, height));
        true
    }

    fn discard(&self, image: u64) {
        self.0.lock().unwrap().retain(|(held, ..)| *held != image);
    }
}

#[test]
fn the_platform_keeps_the_pixels_of_the_pages_it_takes_while_the_reader_has_them() {
    let held = Held::default();
    let platform = held.clone();
    let rig = rig_over(move |services| {
        services
            .loaders
            .render_with(Arc::new(Platform::new(Box::new(platform))));
    });
    let reader = opened(&rig, 2);
    reader.page_visible(0);
    let (image, size) = loop {
        let page = rig.reading(&reader).pages.swap_remove(0);
        if let PageState::Ready {
            image,
            frame_millis,
            plays,
            ..
        } = page.state
        {
            assert_eq!((frame_millis, plays), (vec![0], Some(1)));
            break (image, page.size.expect("a decoded page has its size"));
        }
        rig.notices.recv_timeout(PATIENCE).unwrap();
    };
    assert!(
        held.0
            .lock()
            .unwrap()
            .contains(&(image, size.width, size.height))
    );
    // The platform has the pixels, so Rust hands none over.
    assert!(reader.pin_image(0, image));
    assert!(page_pixels(&reader, 0, image).is_none());
    assert!(page_frame(&reader, 0, image, 0).is_none());

    // The reader leaves: every image is discarded, one that was still being
    // decoded once the platform took it.
    rig.shell.back();
    let left = Instant::now();
    while !held.0.lock().unwrap().is_empty() {
        assert!(left.elapsed() < PATIENCE, "the platform keeps an image");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A WBMP page of 1000 by 1000 clear pixels: more than the desktop host's
/// target box of 640 asks for.
fn large_page() -> Vec<u8> {
    let mut page = vec![0, 0, 0x87, 0x68, 0x87, 0x68];
    page.resize(page.len() + 125 * 1000, 0);
    page
}

type Sharpened = Arc<Mutex<Option<(u32, u32, bool)>>>;

struct Sharp(Sharpened);

impl SharperSink for Sharp {
    fn pixels(&self, pixels: PixelBuffer, hardware: bool) {
        assert_ne!(pixels.address, 0);
        *self.0.lock().unwrap() = Some((pixels.width, pixels.height, hardware));
    }
}

fn page_sharper(reader: &Reader, index: u32, image: u64) -> Option<(u32, u32, bool)> {
    let lent = Sharpened::default();
    let answered = reader.page_sharper(index, image, Box::new(Sharp(Arc::clone(&lent))));
    let pixels = *lent.lock().unwrap();
    assert_eq!(answered, pixels.is_some());
    pixels
}

#[test]
fn a_large_page_is_read_for_the_viewport_and_sharpened_on_request() {
    let rig = rig();
    let path = rig.files.path().join("large.cbz");
    let mut zip = ZipWriter::new(std::fs::File::create(&path).unwrap());
    zip.start_file("1.wbmp", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(&large_page()).unwrap();
    zip.finish().unwrap();
    let reader = rig.read(path.to_str().unwrap());
    rig.reading(&reader);
    reader.viewport(100, 200);
    // The page may have been decoded before the viewport was told.
    reader.retry(0, false);
    let full = PageSize {
        width: 1000,
        height: 1000,
    };
    let (image, layout) = loop {
        let page = rig.reading(&reader).pages.swap_remove(0);
        if let PageState::Ready {
            image,
            layout,
            sharper: true,
            ..
        } = page.state
        {
            assert_eq!(page.size, Some(full));
            break (image, layout);
        }
        rig.notices.recv_timeout(PATIENCE).unwrap();
    };
    assert_eq!(layout, full);
    assert!(reader.pin_image(0, image));
    let read = page_pixels(&reader, 0, image).unwrap();
    assert_eq!((read.width, read.height), (640, 640));

    let (width, height, _) = page_sharper(&reader, 0, image).unwrap();
    assert_eq!((width, height), (1000, 1000));
    assert!(page_sharper(&reader, 0, image + 1).is_none());
    reader.forget_sharper();
    reader.page_released(0);
    assert!(page_sharper(&reader, 0, image).is_none());
    let other = Reader::open(&rig.shell, u64::MAX);
    assert!(page_sharper(&other, 0, image).is_none());
    other.forget_sharper();
    other.viewport(1, 1);
}

#[test]
fn the_slider_asks_the_viewer_to_move_and_a_shown_page_moves_the_slider() {
    let rig = rig();
    let reader = opened(&rig, 5);
    assert_eq!(rig.reading(&reader).moves, 0);
    reader.slider_to(4);
    let reading = rig.reading(&reader);
    assert_eq!((reading.slider, reading.moves), (4, 1));
    assert_eq!(reader.take_moves(), [ReaderMove::To { index: 3 }]);
    assert_eq!(reader.take_moves(), [] as [_; 0]);
    reader.touch_released();
    reader.page_shown(1);
    assert_eq!(rig.reading(&reader).slider, 2);
}

#[test]
fn taps_and_keys_turn_pages_and_toggle_the_bars() {
    let rig = rig();
    let reader = opened(&rig, 5);
    reader.page_shown(1);
    let regions = rig.reading(&reader).regions;
    let zone = regions
        .iter()
        .find(|region| matches!(region.zone, NavZone::Left | NavZone::Right))
        .expect("the default layout has a left or right zone");
    let (x, y) = (
        f32::midpoint(zone.left, zone.right),
        f32::midpoint(zone.top, zone.bottom),
    );
    reader.tap(0.5, 0.5, None, None);
    assert!(rig.reading(&reader).bars);
    reader.tap(0.5, 0.5, None, None);
    assert!(!rig.reading(&reader).bars);
    reader.tap(x, y, None, None);
    assert!(matches!(
        reader.take_moves().as_slice(),
        [ReaderMove::To { index: 0 | 2 }]
    ));
    reader.set_flag(ReaderFlag::NavigateToPan, true);
    reader.tap(x, y, Some(3.0), Some(3.0));
    assert!(matches!(
        reader.take_moves().as_slice(),
        [ReaderMove::Pan { .. }]
    ));
    reader.tap(x, y, Some(0.5), Some(0.5));
    assert!(matches!(
        reader.take_moves().as_slice(),
        [ReaderMove::To { .. }]
    ));
    assert!(reader.key(ReaderKey::Down, true));
    assert_eq!(reader.take_moves(), [ReaderMove::To { index: 2 }]);
    assert!(!reader.key(ReaderKey::Down, false));
    assert!(!reader.key(ReaderKey::VolumeDown, true));
    assert_eq!(reader.double_tap(None), ReaderDoubleTap::Ignore);
    assert_eq!(reader.double_tap(Some(0.0)), ReaderDoubleTap::ZoomIn);
    assert_eq!(reader.double_tap(Some(0.5)), ReaderDoubleTap::ResetZoom);
}

#[test]
fn settings_are_stored_and_shown_and_the_sheet_follows_its_pages() {
    let rig = rig();
    let reader = opened(&rig, 2);
    reader.open_settings();
    let dialog = rig
        .shown(&reader, |snapshot| snapshot.dialog.is_some())
        .dialog;
    assert_eq!(
        dialog,
        Some(ReaderDialog::Settings {
            page: ReaderSettingsPage::Mode
        })
    );
    reader.settings_page(ReaderSettingsPage::ColorFilter);
    assert!(!rig.reading(&reader).bars);
    reader.set_flag(ReaderFlag::GrayScale, true);
    reader.set_flag(ReaderFlag::CustomBrightness, true);
    reader.set_choice(ReaderChoice::BrightnessValue, -40);
    reader.set_choice(ReaderChoice::ColorFilterValue, i32::MIN);
    reader.set_flag(ReaderFlag::ColorFilter, true);
    let snapshot = reader.snapshot(0).unwrap();
    assert!(snapshot.settings.gray_scale);
    assert_eq!(snapshot.settings.brightness_value, -40);
    let ReaderBody::Reading { reading } = snapshot.body else {
        panic!("the pages show");
    };
    assert_eq!(reading.dimming, Some(-40));
    assert_eq!(reading.color.unwrap().argb, 0x8000_0000);
    reader.set_choice(ReaderChoice::ReadingMode, 2);
    let ReaderBody::Reading { reading } = reader.snapshot(0).unwrap().body else {
        panic!("the pages show");
    };
    assert_eq!(reading.mode, ReaderMode::RightToLeft);
    assert!(reading.reversed);
    reader.dismiss_dialog();
    assert_eq!(reader.snapshot(0).unwrap().dialog, None);
}

#[test]
fn the_extended_filter_modes_need_android_9() {
    let modes = |sdk| {
        super::texts::texts(Catalog::new(Locale::Base), sdk)
            .options
            .color_filter_mode
            .len()
    };
    assert_eq!(modes(27), 3);
    for sdk in [0, 28, 34] {
        assert_eq!(modes(sdk), 6);
    }

    let rig = rig();
    let reader = opened(&rig, 1);
    rig.reading(&reader);
    reader.set_flag(ReaderFlag::ColorFilter, true);
    reader.set_choice(ReaderChoice::ColorFilterMode, 3);
    let limited = |sdk| {
        let mut snapshot = reader.snapshot(0).unwrap();
        super::convert::limit_filter_mode(&mut snapshot, sdk);
        let ReaderBody::Reading { reading } = snapshot.body else {
            panic!("the pages show");
        };
        (
            snapshot.settings.color_filter_mode,
            reading.color.unwrap().blend,
        )
    };
    assert_eq!(limited(27), (0, OverlayBlend::Normal));
    assert_eq!(limited(28), (3, OverlayBlend::Overlay));
    reader.set_choice(ReaderChoice::ColorFilterMode, 2);
    assert_eq!(limited(27), (2, OverlayBlend::Screen));
}

#[test]
fn a_long_press_opens_the_page_sheet_and_its_actions_answer() {
    let rig = rig();
    let reader = opened(&rig, 2);
    reader.page_pressed(1);
    assert_eq!(
        reader.snapshot(0).unwrap().dialog,
        Some(ReaderDialog::Page { index: 1 })
    );
    reader.retry(1, false);
    reader.retry(1, true);
    reader.share(1);
    let shown = rig.shown(&reader, |snapshot| snapshot.notice.is_some());
    assert_ne!(shown.notice.unwrap(), "");
    reader.copy(1);
    reader.save(1);
    reader.save_to(1);
    reader.dismiss_notice();
}

#[test]
fn a_locked_archive_asks_for_its_password_until_one_is_right() {
    let rig = rig();
    let path = rig.archive("locked.cbz", 2, Some("secret"));
    let reader = rig.read(&path);
    let asked = rig.shown(&reader, |snapshot| snapshot.body == ReaderBody::Locked);
    assert_eq!(
        asked.dialog,
        Some(ReaderDialog::Password {
            error: None,
            busy: false
        })
    );
    reader.password_entered("");
    let empty = rig.shown(&reader, |snapshot| {
        matches!(
            snapshot.dialog,
            Some(ReaderDialog::Password { error: Some(_), .. })
        )
    });
    assert_eq!(
        empty.dialog,
        Some(ReaderDialog::Password {
            error: Some("Password can't be empty".to_owned()),
            busy: false
        })
    );
    reader.password_entered("wrong");
    let wrong = rig.shown(&reader, |snapshot| {
        snapshot.dialog
            != Some(ReaderDialog::Password {
                error: Some("Password can't be empty".to_owned()),
                busy: false,
            })
            && matches!(
                snapshot.dialog,
                Some(ReaderDialog::Password { busy: false, .. })
            )
    });
    assert!(matches!(
        wrong.dialog,
        Some(ReaderDialog::Password { error: Some(_), .. })
    ));
    reader.password_entered("secret");
    rig.reading(&reader);
    assert_eq!(reader.snapshot(0).unwrap().dialog, None);
}

#[test]
fn dismissing_the_password_dialog_leaves_the_reader() {
    let rig = rig();
    let path = rig.archive("locked.cbz", 2, Some("secret"));
    let reader = rig.read(&path);
    rig.shown(&reader, |snapshot| snapshot.body == ReaderBody::Locked);
    reader.password_dismissed();
    let snapshot = until(&rig.shell, &rig.notices, |snapshot| {
        !snapshot
            .stack
            .iter()
            .any(|entry| matches!(entry.destination, Destination::ReaderArchive { .. }))
    });
    assert_eq!(snapshot.stack.len(), 1);
    assert!(reader.snapshot(0).is_none());
}

#[test]
fn an_archive_that_is_missing_shows_why() {
    let rig = rig();
    let path = rig.files.path().join("none.cbz");
    let reader = rig.read(path.to_str().unwrap());
    let snapshot = rig.shown(&reader, |snapshot| {
        matches!(snapshot.body, ReaderBody::Failed { .. })
    });
    let ReaderBody::Failed { message } = snapshot.body else {
        unreachable!("the body was checked");
    };
    assert_ne!(message, "");
}

#[test]
fn a_handle_of_another_entry_has_nothing_to_show_or_do() {
    let rig = rig();
    let reader = opened(&rig, 1);
    let top = rig.shell.snapshot().stack.last().unwrap().id;
    let other = Reader::open(&rig.shell, top + 100);
    assert!(other.snapshot(0).is_none());
    assert!(!other.pin_image(0, 1));
    assert!(page_pixels(&other, 0, 1).is_none());
    assert_eq!(other.take_moves(), [] as [_; 0]);
    assert!(!other.key(ReaderKey::Down, true));
    assert_eq!(other.double_tap(None), ReaderDoubleTap::Ignore);
    other.page_visible(0);
    other.set_flag(ReaderFlag::Fullscreen, true);
    drop(reader);
}

#[test]
fn the_texts_come_from_the_catalog_and_the_pager_direction_from_the_domain() {
    let rig = rig();
    let reader = opened(&rig, 1);
    let texts = reader.texts();
    assert_eq!(texts.action_share, "Share");
    assert_eq!(texts.options.reading_mode.len(), 6);
    assert_eq!(texts.options.side_padding[5].value, 25);
    assert_eq!(texts.options.reader_theme[2].value, 0);
    assert_eq!(
        reader.pager_layout(true, false, false),
        PagerLayout {
            rtl: true,
            reverse_layout: true
        }
    );
    assert_eq!(
        reader.pager_layout(true, false, true),
        PagerLayout {
            rtl: false,
            reverse_layout: false
        }
    );
}

#[test]
fn page_frame_taps_and_wheel_drive_the_reader_surface() {
    let rig = rig();
    let reader = opened(&rig, 2);
    reader.page_visible(0);
    let image = loop {
        let reading = rig.reading(&reader);
        if let PageState::Ready { image, .. } = reading.pages[0].state {
            break image;
        }
        rig.notices.recv_timeout(PATIENCE).unwrap();
    };
    assert!(
        page_frame(&reader, 0, image, 0).is_none(),
        "the page is not pinned"
    );
    assert!(reader.pin_image(0, image));
    assert!(page_frame(&reader, 0, image, 0).is_some());
    assert!(page_frame(&reader, 0, image + 1, 0).is_none());
    reader.tap(0.1, 0.5, Some(1.0), Some(1.0));
    reader.tap(0.9, 0.5, Some(1.0), Some(1.0));
    reader.tap(0.5, 0.5, None, None);
    reader.wheel(true);
    reader.wheel(false);
    reader.page_released(0);
}
