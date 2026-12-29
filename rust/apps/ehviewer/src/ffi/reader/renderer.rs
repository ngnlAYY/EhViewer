//! The platform's keeper of the still pages' pixels.

use std::fmt;

use ehviewer_reader::picture::{Content, Renderer, Residency};

use super::super::images::buffer;
use super::PageSize;

/// What keeps the pixels of the reader's still pages on the platform, so the
/// viewer draws a page without asking Rust for its pixels. The decoder's
/// thread calls [`upload`](Self::upload) as a decode ends.
#[uniffi::export(callback_interface)]
pub trait PageRenderer: Send + Sync {
    /// Takes the pixels of image `image`: `width` by `height` pixels of four
    /// bytes each (red, green, blue and alpha, the colors multiplied by the
    /// alpha), row by row, at `address` in the memory of the process. The
    /// bytes are readable until the call returns. `layout` is the size the
    /// image is laid out at, which is larger than the pixels' when the page
    /// has more of them. `hardware` says the image is small enough to live
    /// in a texture. Returns false when the platform keeps none of the
    /// pixels: Rust keeps them then, and
    /// [`Reader::page_pixels`](super::Reader::page_pixels) lends them.
    fn upload(
        &self,
        image: u64,
        width: u32,
        height: u32,
        layout: PageSize,
        address: u64,
        hardware: bool,
    ) -> bool;

    /// Image `image`, which the platform took, is neither cached nor shown
    /// any more: the platform frees its pixels. It is called once for each
    /// image, on an arbitrary thread.
    fn discard(&self, image: u64);
}

/// A [`PageRenderer`] as the renderer of the page loaders.
pub(crate) struct Platform(Box<dyn PageRenderer>);

impl Platform {
    pub(crate) fn new(renderer: Box<dyn PageRenderer>) -> Self {
        Self(renderer)
    }
}

impl fmt::Debug for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Platform")
    }
}

impl Renderer for Platform {
    fn upload(&self, id: u64, content: &Content) -> bool {
        let Some(pixels) = buffer(content, 0).filter(|_| content.frames.len() == 1) else {
            return false;
        };
        self.0.upload(
            id,
            pixels.width,
            pixels.height,
            content.layout.into(),
            pixels.address,
            content.residency == Residency::Hardware,
        )
    }

    fn discard(&self, id: u64) {
        self.0.discard(id);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use ehviewer_reader::picture::{Format, Frame, Image, Size};

    use super::*;

    #[derive(Debug, Eq, PartialEq)]
    enum Call {
        Upload {
            image: u64,
            width: u32,
            height: u32,
            layout: PageSize,
            hardware: bool,
        },
        Discard(u64),
    }

    struct Recorder(Arc<Mutex<Vec<Call>>>);

    impl PageRenderer for Recorder {
        fn upload(
            &self,
            image: u64,
            width: u32,
            height: u32,
            layout: PageSize,
            address: u64,
            hardware: bool,
        ) -> bool {
            assert_ne!(address, 0);
            self.0.lock().unwrap().push(Call::Upload {
                image,
                width,
                height,
                layout,
                hardware,
            });
            true
        }

        fn discard(&self, image: u64) {
            self.0.lock().unwrap().push(Call::Discard(image));
        }
    }

    fn content(width: u32, height: u32, bytes: usize, frames: usize) -> Content {
        Content {
            width,
            height,
            layout: Size { width, height },
            source: Size { width, height },
            format: Format::Png,
            residency: Residency::Hardware,
            frames: (0..frames)
                .map(|_| Frame {
                    rgba: vec![7; bytes],
                    duration: Duration::ZERO,
                })
                .collect(),
            playback: None,
            plays: Some(1),
        }
    }

    #[test]
    fn a_still_image_goes_to_the_platform_with_its_size_and_is_discarded_once() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let platform = Platform::new(Box::new(Recorder(Arc::clone(&calls))));
        assert_eq!(format!("{platform:?}"), "Platform");
        let renderer: Arc<dyn Renderer> = Arc::new(platform);
        let reading = Content {
            layout: Size {
                width: 4,
                height: 6,
            },
            ..content(2, 3, 24, 1)
        };
        let image = Image::uploaded(reading, &renderer);
        assert!(image.is_uploaded());
        let software = Content {
            residency: Residency::Software,
            ..content(1, 1, 4, 1)
        };
        let second = Image::uploaded(software, &renderer);
        let first = image.id();
        drop(image);
        assert_eq!(
            *calls.lock().unwrap(),
            [
                Call::Upload {
                    image: first,
                    width: 2,
                    height: 3,
                    layout: PageSize {
                        width: 4,
                        height: 6,
                    },
                    hardware: true,
                },
                Call::Upload {
                    image: second.id(),
                    width: 1,
                    height: 1,
                    layout: PageSize {
                        width: 1,
                        height: 1,
                    },
                    hardware: false,
                },
                Call::Discard(first),
            ]
        );
    }

    #[test]
    fn pixels_that_do_not_match_their_size_stay_in_rust() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let platform = Platform::new(Box::new(Recorder(Arc::clone(&calls))));
        // Fewer bytes than the size says, no pixels, and two frames.
        assert!(!platform.upload(1, &content(2, 3, 20, 1)));
        assert!(!platform.upload(2, &content(0, 3, 0, 1)));
        assert!(!platform.upload(3, &content(1, 1, 4, 2)));
        assert!(calls.lock().unwrap().is_empty());
    }
}
