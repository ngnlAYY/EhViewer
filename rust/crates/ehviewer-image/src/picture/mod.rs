//! The decoded image value a renderer uploads.
//!
//! An [`Image`] owns decoded [`Content`] and counts its users: the page cache
//! holds the first count, and a reader that shows the image takes a [`Pin`]
//! so the pixels outlive an eviction. The pixels are dropped when the last
//! count is released. A [`Renderer`] can keep the pixels of a still image in
//! its own memory instead: the image then holds none, and tells the renderer
//! when its last count is released.

mod playback;

use std::fmt;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_locks::Locked;

pub use playback::{Forward, Playback};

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
    /// Every pixel is opaque, so its colors are the same either way.
    Opaque,
}

/// Where a renderer should keep the pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Residency {
    /// The image is small enough for a GPU-resident texture.
    Hardware,
    /// The image stays in CPU memory.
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
    /// The size a viewer lays the image out at: the pixel size, or the larger
    /// size of the full rendition for a reading one.
    pub layout: Size,
    /// The size of the image in the file, turned upright: before it is shrunk
    /// and before its border is cropped.
    pub source: Size,
    /// The format the image came from.
    pub format: Format,
    /// Where the pixels should live.
    pub residency: Residency,
    /// One frame for a still image and the animation's frames otherwise, or
    /// only its first with a `playback`.
    pub frames: Vec<Frame>,
    /// What decodes the frames of an animation that keeps only its first.
    pub playback: Option<Arc<Playback>>,
    /// How many times the animation plays; `None` plays forever.
    pub plays: Option<u32>,
}

impl Content {
    /// Whether the image has more than one frame.
    #[must_use]
    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1 || self.playback.is_some()
    }

    /// The bytes the frames and the playback occupy.
    #[must_use]
    pub fn allocation_size(&self) -> u64 {
        let playback = self
            .playback
            .as_ref()
            .map_or(0, |playback| playback.held_bytes());
        self.frames
            .iter()
            .map(|frame| u64::try_from(frame.rgba.len()).unwrap_or(u64::MAX))
            .fold(playback, u64::saturating_add)
    }

    /// How long each frame of the animation shows.
    #[must_use]
    pub fn durations(&self) -> Vec<Duration> {
        match &self.playback {
            Some(playback) => playback.durations().to_vec(),
            None => self.frames.iter().map(|frame| frame.duration).collect(),
        }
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

/// What draws the images and can keep the pixels of a still one in its own
/// memory, such as a bitmap of the platform or a texture, so that it draws
/// them without another copy.
pub trait Renderer: fmt::Debug + Send + Sync {
    /// Takes the pixels of the still image `id`; false when the renderer
    /// keeps none of them, and the image keeps its own.
    fn upload(&self, id: u64, content: &Content) -> bool;

    /// Image `id`, whose pixels the renderer took, lost its last user: the
    /// renderer frees them.
    fn discard(&self, id: u64);
}

#[derive(Debug)]
enum Pixels {
    Decoded(Arc<Content>),
    Uploaded(Arc<dyn Renderer>),
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A decoded page image with a user count.
#[derive(Debug)]
pub struct Image {
    id: u64,
    users: AtomicUsize,
    pixels: Mutex<Option<Pixels>>,
    width: u32,
    height: u32,
    layout: Size,
    allocation_size: u64,
    durations: Vec<Duration>,
    plays: Option<u32>,
}

impl Image {
    /// An image with one user, its owner.
    #[must_use]
    pub fn new(content: Content) -> Arc<Self> {
        Self::with(content, |_, content| Pixels::Decoded(Arc::new(content)))
    }

    /// An image with one user, its owner, whose pixels `renderer` keeps
    /// when the image is still and the renderer takes them.
    #[must_use]
    pub fn uploaded(content: Content, renderer: &Arc<dyn Renderer>) -> Arc<Self> {
        Self::with(content, |id, content| {
            if !content.is_animated() && renderer.upload(id, &content) {
                Pixels::Uploaded(Arc::clone(renderer))
            } else {
                Pixels::Decoded(Arc::new(content))
            }
        })
    }

    fn with(content: Content, place: impl FnOnce(u64, Content) -> Pixels) -> Arc<Self> {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        Arc::new(Self {
            id,
            users: AtomicUsize::new(1),
            width: content.width,
            height: content.height,
            layout: content.layout,
            allocation_size: content.allocation_size(),
            durations: content.durations(),
            plays: content.plays,
            pixels: Mutex::new(Some(place(id, content))),
        })
    }

    /// The identity of the image: no two images of a process share one, so a
    /// viewer can tell a page's new image from its old one.
    #[must_use]
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Width and height in pixels.
    #[must_use]
    pub fn size(&self) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }

    /// The size a viewer lays the image out at.
    #[must_use]
    pub fn layout(&self) -> Size {
        self.layout
    }

    /// Whether the page has more pixels than the image: its full rendition is
    /// sharper when it is drawn wider than [`Image::size`].
    #[must_use]
    pub fn sharper(&self) -> bool {
        self.layout != self.size()
    }

    /// The bytes the decoded content occupied, which is the measure the page
    /// cache uses.
    #[must_use]
    pub fn allocation_size(&self) -> u64 {
        self.allocation_size
    }

    /// How long each frame shows: one zero for a still image.
    #[must_use]
    pub fn durations(&self) -> &[Duration] {
        &self.durations
    }

    /// How many times the animation plays; `None` plays forever.
    #[must_use]
    pub fn plays(&self) -> Option<u32> {
        self.plays
    }

    /// The pixels, or `None` while a renderer keeps them and once the last
    /// user released the image.
    #[must_use]
    pub fn content(&self) -> Option<Arc<Content>> {
        match &*self.pixels.locked() {
            Some(Pixels::Decoded(content)) => Some(Arc::clone(content)),
            Some(Pixels::Uploaded(_)) | None => None,
        }
    }

    /// Whether a renderer keeps the pixels.
    #[must_use]
    pub fn is_uploaded(&self) -> bool {
        matches!(&*self.pixels.locked(), Some(Pixels::Uploaded(_)))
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
    /// pixels. The owner calls this once, when it gives the image up; every
    /// other user drops its [`Pin`].
    pub fn unpin(&self) -> bool {
        let last = self.users.fetch_sub(1, Ordering::SeqCst) == 1;
        if last {
            self.free();
        }
        last
    }

    /// Drops the pixels; a renderer that keeps them is told, with the image
    /// unlocked.
    fn free(&self) {
        let freed = self.pixels.locked().take();
        if let Some(Pixels::Uploaded(renderer)) = freed {
            renderer.discard(self.id);
        }
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        self.free();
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
