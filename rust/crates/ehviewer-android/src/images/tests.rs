use ehviewer_image::decode::Decoder as _;
use ehviewer_image::decode::{
    DecodeOptions, Error, PlatformDecoder, PlatformFormat, PlatformRequest, Rendition,
    StandardDecoder,
};
use ehviewer_image::picture::{Alpha, Format, Size};
use std::sync::{Arc, Mutex};

use super::{Bitmap, BitmapDecoder, Failure, PlatformImages};

/// The sources and target edges a [`Fake`] was asked for.
type Requests = Arc<Mutex<Vec<(Vec<u8>, u32)>>>;

#[derive(Debug)]
struct Fake {
    answer: Result<Bitmap, Failure>,
    requests: Requests,
}

impl BitmapDecoder for Fake {
    fn decode(&self, source: &[u8], target_edge: u32) -> Result<Bitmap, Failure> {
        self.requests
            .lock()
            .unwrap()
            .push((source.to_vec(), target_edge));
        self.answer.clone()
    }
}

fn device(sdk: u32, answer: Result<Bitmap, Failure>) -> (PlatformImages<Fake>, Requests) {
    let requests = Arc::default();
    let fake = Fake {
        answer,
        requests: Arc::clone(&requests),
    };
    (PlatformImages::new(sdk, fake), requests)
}

fn bitmap() -> Bitmap {
    Bitmap {
        width: 1,
        height: 2,
        source: Size {
            width: 4,
            height: 8,
        },
        rgba: vec![1, 2, 3, 4, 5, 6, 7, 8],
    }
}

fn request(format: PlatformFormat) -> PlatformRequest<'static> {
    PlatformRequest {
        format,
        source: b"image",
        target_edge: 1440,
    }
}

#[test]
fn heic_needs_api_28_and_avif_api_31() {
    for (sdk, heic, avif) in [
        (27, false, false),
        (28, true, false),
        (30, true, false),
        (31, true, true),
    ] {
        let (images, _) = device(sdk, Ok(bitmap()));
        assert_eq!(images.supports(PlatformFormat::Heic), heic, "{sdk}");
        assert_eq!(images.supports(PlatformFormat::Avif), avif, "{sdk}");
    }
}

#[test]
fn a_format_the_device_lacks_is_not_decoded() {
    let (images, requests) = device(30, Ok(bitmap()));
    assert!(matches!(
        images.decode(&request(PlatformFormat::Avif)),
        Err(Error::PlatformRequired(PlatformFormat::Avif))
    ));
    assert!(requests.lock().unwrap().is_empty());
}

#[test]
fn the_bitmap_is_premultiplied_and_asked_for_the_target_edge() {
    let (images, requests) = device(31, Ok(bitmap()));
    let image = images.decode(&request(PlatformFormat::Avif)).unwrap();
    assert_eq!((image.width, image.height), (1, 2));
    assert_eq!(
        image.source,
        Size {
            width: 4,
            height: 8
        }
    );
    assert_eq!(image.rgba, [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(image.alpha, Alpha::Premultiplied);
    assert_eq!(*requests.lock().unwrap(), [(b"image".to_vec(), 1440)]);
}

#[test]
fn failures_keep_their_kind() {
    let (images, _) = device(31, Err(Failure::Corrupt(String::from("no decoder"))));
    assert!(matches!(
        images.decode(&request(PlatformFormat::Heic)),
        Err(Error::Corrupt(message)) if message == "no decoder"
    ));
    let (images, _) = device(31, Err(Failure::OutOfMemory));
    assert!(matches!(
        images.decode(&request(PlatformFormat::Heic)),
        Err(Error::OutOfMemory)
    ));
}

#[test]
fn the_standard_decoder_reads_a_heic_page_through_it() {
    let (images, _) = device(28, Ok(bitmap()));
    let options = DecodeOptions {
        target_edge: 1440,
        hardware_threshold: 16_384,
        hardware_crop_supported: true,
        crop_border: false,
        first_frame_only: false,
    };
    let decoder = StandardDecoder::new(options).with_platform(Arc::new(images));
    let heic = b"\0\0\0\x18ftypheic\0\0\0\0heicmif1".to_vec();
    let content = decoder.decode(heic, Rendition::Full).unwrap();
    assert_eq!(
        (content.format, content.width, content.height),
        (Format::Heic, 1, 2)
    );
    let avif = b"\0\0\0\x1cftypavif\0\0\0\0avifmif1miaf".to_vec();
    assert!(matches!(
        decoder.decode(avif, Rendition::Full),
        Err(Error::PlatformRequired(PlatformFormat::Avif))
    ));
}
