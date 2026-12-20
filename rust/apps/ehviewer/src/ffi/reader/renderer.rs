//! The platform's keeper of the still pages' pixels.

use std::fmt;

use ehviewer_reader::picture::{Content, Renderer, Residency};

/// What keeps the pixels of the reader's still pages on the platform, so the
/// viewer draws a page without asking Rust for its pixels. The decoder's
/// thread calls it as a decode ends.
#[uniffi::export(callback_interface)]
pub trait PageRenderer: Send + Sync {
    /// Takes the pixels of image `image`: `width` by `height` pixels of four
    /// bytes each (red, green, blue and alpha, the colors multiplied by the
    /// alpha), row by row, at `address` in the memory of the process. The
    /// bytes are readable until the call returns. `hardware` says the image
    /// is small enough to live in a texture. Returns false when the platform
    /// keeps none of the pixels: Rust keeps them then, and
    /// [`Reader::page_pixels`](super::Reader::page_pixels) gives them.
    fn upload(&self, image: u64, width: u32, height: u32, address: u64, hardware: bool) -> bool;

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
        let [frame] = content.frames.as_slice() else {
            return false;
        };
        let bytes = u64::from(content.width) * u64::from(content.height) * 4;
        // The platform reads as many bytes as the size says.
        if bytes == 0 || u64::try_from(frame.rgba.len()).ok() != Some(bytes) {
            return false;
        }
        self.0.upload(
            id,
            content.width,
            content.height,
            frame.rgba.as_ptr().addr() as u64,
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

    use ehviewer_reader::picture::{Format, Frame, Image};

    use super::*;

    /// What the platform was told.
    #[derive(Debug, Eq, PartialEq)]
    enum Call {
        Upload {
            image: u64,
            width: u32,
            height: u32,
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
            address: u64,
            hardware: bool,
        ) -> bool {
            assert_ne!(address, 0);
            self.0.lock().unwrap().push(Call::Upload {
                image,
                width,
                height,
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
            format: Format::Png,
            residency: Residency::Hardware,
            frames: (0..frames)
                .map(|_| Frame {
                    rgba: vec![7; bytes],
                    duration: Duration::ZERO,
                })
                .collect(),
            plays: Some(1),
        }
    }

    #[test]
    fn a_still_image_goes_to_the_platform_with_its_size_and_is_discarded_once() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let platform = Platform::new(Box::new(Recorder(Arc::clone(&calls))));
        assert_eq!(format!("{platform:?}"), "Platform");
        let renderer: Arc<dyn Renderer> = Arc::new(platform);
        let image = Image::uploaded(content(2, 3, 24, 1), &renderer);
        assert!(image.is_uploaded());
        let software = Content {
            residency: Residency::Software,
            ..content(1, 1, 4, 1)
        };
        let second = Image::uploaded(software, &renderer);
        drop(image);
        assert_eq!(
            *calls.lock().unwrap(),
            [
                Call::Upload {
                    image: second.id() - 1,
                    width: 2,
                    height: 3,
                    hardware: true,
                },
                Call::Upload {
                    image: second.id(),
                    width: 1,
                    height: 1,
                    hardware: false,
                },
                Call::Discard(second.id() - 1),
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
