//! How the loader uses the two renditions of a page, and what a decoder without
//! an option does when it is told of it.

use std::sync::{Arc, Mutex};

use ehviewer_domain::reader_navigation::Mode;
use ehviewer_image::decode::{Decoder, Error, Rendition, View};
use ehviewer_image::picture::{Content, Size};

use crate::fixtures::{Scripted, content};
use crate::loader::{Fake, is_ready, loader_with, ready_image, until};

const fn size(width: u32, height: u32) -> Size {
    Size { width, height }
}

/// A continuous column `width` pixels wide.
fn column(width: u32) -> View {
    View {
        viewport: Some(size(width, width * 2)),
        mode: Mode::Webtoon,
        scale_type: 1,
        landscape_zoom: false,
    }
}

/// A decoder of pages smaller than their layout that records what it is told.
#[derive(Debug, Default)]
struct Told {
    renditions: Mutex<Vec<Rendition>>,
    views: Mutex<Vec<View>>,
}

impl Decoder for Told {
    fn decode(&self, _source: Vec<u8>, rendition: Rendition) -> Result<Content, Error> {
        self.renditions.lock().unwrap().push(rendition);
        Ok(Content {
            layout: size(3, 4),
            ..content(4)
        })
    }

    fn set_view(&self, view: View) {
        self.views.lock().unwrap().push(view);
    }
}

#[tokio::test]
async fn the_loader_reads_pages_and_lays_them_out_at_their_full_size() {
    let fake = Fake::stored(1);
    let told = Arc::new(Told::default());
    let loader = loader_with(&fake, told.clone(), 1000);
    loader.request(0).unwrap();
    let image = ready_image(&until(&loader, 0, is_ready).await);
    assert_eq!(loader.pages()[0].size(), Some(size(3, 4)));
    loader.set_view(column(100));
    assert_eq!(*told.views.lock().unwrap(), [column(100)]);
    // The page keeps its image, and nothing is decoded again.
    loader.request(0).unwrap();
    let kept = ready_image(&loader.pages()[0].status());
    assert_eq!(kept.id(), image.id());
    assert_eq!(*told.renditions.lock().unwrap(), [Rendition::Reading]);
}

#[tokio::test]
async fn a_decoder_without_reading_renditions_ignores_the_view() {
    let fake = Fake::stored(1);
    let loader = loader_with(&fake, Arc::new(Scripted::new(4, Vec::new())), 1000);
    loader.set_view(column(100));
    loader.request(0).unwrap();
    let image = ready_image(&until(&loader, 0, is_ready).await);
    assert_eq!(image.content().unwrap().layout, content(4).layout);
}

/// The bytes of a 2800 x 4000 page read on a screen 1440 pixels wide.
const READ_PAGE: usize = 1920 * 2743 * 4;

#[tokio::test]
async fn pages_at_their_reading_size_are_decoded_ahead_and_kept_behind() {
    let fake = Fake::stored(10);
    let decoder = Arc::new(Scripted::new(READ_PAGE, Vec::new()));
    let loader = loader_with(&fake, decoder.clone(), 128 * 1024 * 1024);
    for shown in 0..3 {
        loader.set_start_page(shown);
        loader.request(shown).unwrap();
        for index in shown..=shown + 2 {
            until(&loader, index, is_ready).await;
        }
        loader.cancel_request(shown);
    }
    loader.set_start_page(1);
    loader.request(1).unwrap();
    assert!(is_ready(&loader.pages()[1].status()));
    assert_eq!(decoder.calls.load(std::sync::atomic::Ordering::SeqCst), 5);
}

#[test]
fn a_decoder_without_the_crop_option_ignores_the_switch() {
    let decoder = Scripted::new(4, Vec::new());
    decoder.set_crop_border(true);
    assert!(decoder.decode(Vec::new(), Rendition::Full).is_ok());
}
