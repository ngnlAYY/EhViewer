//! The decoded image value a renderer uploads.
//!
//! An [`Image`] owns decoded [`Content`] and counts its users: the page cache
//! holds the first count, and a reader that shows the image takes a [`Pin`]
//! so the pixels outlive an eviction. The pixels are dropped when the last
//! count is released.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::locks::Locked;

/// The container format an image was decoded from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Format {
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
    /// GIF, still or animated.
    Gif,
    /// WebP, still or animated.
    WebP,
    /// Windows bitmap.
    Bmp,
    /// Windows icon.
    Ico,
    /// Wireless bitmap, type 0.
    Wbmp,
    /// HEIC or HEIF, decoded by the platform.
    Heic,
    /// AVIF, decoded by the platform.
    Avif,
}

/// How the color channels of pixels a decoder reads relate to the alpha
/// channel.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Alpha {
    /// Color channels are independent of alpha.
    Straight,
    /// Color channels are already multiplied by alpha.
    Premultiplied,
}

/// Where a renderer should keep the pixels.
///
/// The decision is data: decoding only states it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Residency {
    /// The image is small enough for a GPU-resident texture.
    Hardware,
    /// The image stays in CPU memory and is uploaded in pieces or scaled.
    Software,
}

/// One frame of pixels, four bytes (red, green, blue, alpha) per pixel in
/// row-major order, the colors multiplied by the alpha.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Frame {
    /// The pixels of the whole image.
    pub rgba: Vec<u8>,
    /// How long the frame shows; zero for a still image.
    pub duration: Duration,
}

/// Decoded pixels and what a renderer needs to show them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Content {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The format the image came from.
    pub format: Format,
    /// Where the pixels should live.
    pub residency: Residency,
    /// One frame for a still image, the animation's frames otherwise.
    pub frames: Vec<Frame>,
    /// How many times the animation plays; `None` plays forever.
    pub plays: Option<u32>,
}

impl Content {
    /// Whether the image has more than one frame.
    #[must_use]
    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }

    /// The bytes the frames occupy.
    #[must_use]
    pub fn allocation_size(&self) -> u64 {
        self.frames
            .iter()
            .map(|frame| u64::try_from(frame.rgba.len()).unwrap_or(u64::MAX))
            .fold(0, u64::saturating_add)
    }
}

/// The size of an image in pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Size {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// The identity the next image takes.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A decoded page image with a user count.
#[derive(Debug)]
pub struct Image {
    id: u64,
    users: AtomicUsize,
    content: Mutex<Option<Arc<Content>>>,
    width: u32,
    height: u32,
    allocation_size: u64,
}

impl Image {
    /// An image with one user, its owner.
    #[must_use]
    pub fn new(content: Content) -> Arc<Self> {
        Arc::new(Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            users: AtomicUsize::new(1),
            width: content.width,
            height: content.height,
            allocation_size: content.allocation_size(),
            content: Mutex::new(Some(Arc::new(content))),
        })
    }

    /// The identity of the image: no two images of a process share one, so a
    /// viewer can tell a page's new image from its old one.
    #[must_use]
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Width and height in pixels.
    #[must_use]
    pub fn size(&self) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }

    /// The bytes the decoded frames occupied, which is the measure the page
    /// cache uses.
    #[must_use]
    pub fn allocation_size(&self) -> u64 {
        self.allocation_size
    }

    /// The pixels, or `None` once the last user released the image.
    #[must_use]
    pub fn content(&self) -> Option<Arc<Content>> {
        self.content.locked().clone()
    }

    /// The number of users.
    #[must_use]
    pub fn users(&self) -> usize {
        self.users.load(Ordering::SeqCst)
    }

    /// Adds a user unless the image was already released; the pin drops the
    /// user again.
    #[must_use]
    pub fn pin(self: &Arc<Self>) -> Option<Pin> {
        self.users
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |users| {
                (users != 0).then_some(users + 1)
            })
            .ok()
            .map(|_| Pin {
                image: Arc::clone(self),
                released: false,
            })
    }

    /// Drops one user and reports whether it was the last, which frees the
    /// pixels.
    pub(crate) fn unpin(&self) -> bool {
        let last = self.users.fetch_sub(1, Ordering::SeqCst) == 1;
        if last {
            *self.content.locked() = None;
        }
        last
    }
}

/// A user of an [`Image`]; dropping it releases the user.
#[derive(Debug)]
pub struct Pin {
    image: Arc<Image>,
    released: bool,
}

impl Pin {
    /// The pinned image.
    #[must_use]
    pub fn image(&self) -> &Arc<Image> {
        &self.image
    }

    /// Releases the user and reports whether it was the last, which frees the
    /// pixels.
    #[must_use]
    pub fn release(mut self) -> bool {
        self.released = true;
        self.image.unpin()
    }
}

impl Drop for Pin {
    fn drop(&mut self) {
        if !self.released {
            self.image.unpin();
        }
    }
}

#[cfg(test)]
mod tests;
