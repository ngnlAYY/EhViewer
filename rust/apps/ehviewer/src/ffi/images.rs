//! Images for the UI: the thumbnail loader's results as decoded pixels.
//!
//! The Rust core fetches, caches on disk and decodes every thumbnail; the UI
//! asks for one by its key and the listener answers with the decoded pixels
//! or the reason it failed. The pixels are lent, not copied (see
//! [`PixelBuffer`]). The core keeps no decoded image: the UI keeps the bitmaps
//! it shows in its own cache, of the size [`ImageLoader::memory_budget`]
//! reports.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::{GalleryPreview, GalleryPreviewKind};
use ehviewer_locks::Locked;
use ehviewer_reader::picture::{Content, Image};
use ehviewer_thumbnail::error::Error;
use tokio::task::JoinHandle;

use super::inner::Inner;
use crate::services::Services;

/// A thumbnail, named by the key the site stores it under.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ThumbnailKey {
    /// The thumbnail key of the gallery.
    pub key: String,
    /// The gallery the thumbnail belongs to; a downloaded gallery's own file
    /// serves it.
    pub gid: i64,
}

/// The cell of a sprite a preview is cut from, in pixels of the sprite. The
/// picture is the cell without its last column and its last row.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct PreviewClip {
    /// The left edge.
    pub x: i32,
    /// The width.
    pub width: i32,
    /// The height.
    pub height: i32,
}

/// A preview of a gallery's detail page, named by its image: a standalone
/// image, or a clip of a sprite shared with the neighbouring previews.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct PreviewKey {
    /// The address of the image or of the sprite.
    pub url: String,
    /// The clip of a sprite preview.
    pub clip: Option<PreviewClip>,
}

impl PreviewKey {
    pub(super) fn of(request: &ehviewer_thumbnail::request::Request) -> Self {
        Self {
            url: request.url.clone(),
            clip: request.clip.map(|clip| PreviewClip {
                x: clip.x,
                width: clip.width.saturating_add(1),
                height: clip.height.saturating_add(1),
            }),
        }
    }

    fn request(&self) -> ehviewer_thumbnail::request::Request {
        let preview = match self.clip {
            Some(clip) => GalleryPreview {
                kind: GalleryPreviewKind::V2,
                url: self.url.clone(),
                position: 0,
                page_token: String::new(),
                offset_x: Some(clip.x),
                clip_width: Some(clip.width),
                clip_height: Some(clip.height),
            },
            None => GalleryPreview::v1(self.url.as_str(), 0, ""),
        };
        ehviewer_thumbnail::request::Request::preview(&preview)
    }
}

/// Decoded pixels in the memory of the process: `width` by `height` pixels of
/// four bytes each (red, green, blue and alpha, the colors multiplied by the
/// alpha), row by row, `width * height * 4` bytes in all.
///
/// The bytes at `address` are readable only until the call that received the
/// buffer returns, on the thread it is made on: the receiver copies them into
/// its own bitmap inside the call and keeps no address.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct PixelBuffer {
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// The address of the first byte.
    pub address: u64,
}

/// The receiver of pixels the reader lends while the call that asked for them
/// runs.
#[uniffi::export(callback_interface)]
pub trait PixelSink: Send + Sync {
    /// Takes the pixels; `pixels` is readable until this call returns.
    fn pixels(&self, pixels: PixelBuffer);
}

/// Why an image did not load.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ImageFailure {
    /// The services do not run (yet).
    Unavailable,
    /// The request failed or the bytes could not be decoded.
    Failed {
        /// The reason, as text for the log.
        message: String,
    },
}

/// The receiver of one image request; it is called once, on an arbitrary
/// thread, unless the request is cancelled first.
#[uniffi::export(callback_interface)]
pub trait ImageListener: Send + Sync {
    /// The image loaded; `pixels` is readable until this call returns.
    fn loaded(&self, pixels: PixelBuffer);

    /// The image did not load.
    fn failed(&self, failure: ImageFailure);
}

/// A request in progress.
#[derive(uniffi::Object)]
pub struct ImageTicket {
    task: Mutex<Option<JoinHandle<()>>>,
    cancelled: Arc<AtomicBool>,
}

#[uniffi::export]
impl ImageTicket {
    /// Stops the request: a result whose delivery has not begun when this
    /// returns is dropped. A listener call already running goes on, and its
    /// pixels stay readable until it returns.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        if let Some(task) = self.task.locked().take() {
            task.abort();
        }
    }
}

/// The loader of images for the UI.
#[derive(uniffi::Object)]
pub struct ImageLoader {
    inner: Arc<Inner>,
}

impl ImageLoader {
    pub(super) const fn new(inner: Arc<Inner>) -> Self {
        Self { inner }
    }

    /// Runs the `load` the services serve and tells `listener` its result.
    fn spawn<F, Fut>(&self, listener: Box<dyn ImageListener>, load: F) -> Arc<ImageTicket>
    where
        F: FnOnce(Arc<Services>) -> Fut + Send + 'static,
        Fut: Future<Output = Result<Option<Arc<Image>>, Error>> + Send + 'static,
    {
        let cancelled = Arc::new(AtomicBool::new(false));
        let task = if let Some(services) = self.services() {
            let work = Arc::clone(&services);
            let cancelled = Arc::clone(&cancelled);
            Some(services.handle().spawn(async move {
                let loaded = load(work).await;
                // The listener copies and uploads the pixels, which would keep
                // an async worker from the sockets it drives.
                let _ = tokio::task::spawn_blocking(move || {
                    deliver_unless(&cancelled, loaded, listener.as_ref());
                })
                .await;
            }))
        } else {
            listener.failed(ImageFailure::Unavailable);
            None
        };
        Arc::new(ImageTicket {
            task: Mutex::new(task),
            cancelled,
        })
    }

    fn services(&self) -> Option<Arc<Services>> {
        self.inner.state().services.clone()
    }
}

#[uniffi::export]
impl ImageLoader {
    /// Loads the thumbnail `key`; `listener` is told the result.
    #[must_use]
    pub fn request(&self, key: ThumbnailKey, listener: Box<dyn ImageListener>) -> Arc<ImageTicket> {
        self.spawn(listener, move |services| async move {
            let request = cover(&services, &key);
            services.images.loader().load(&request).await
        })
    }

    /// Loads the picture at `address`, such as the account's avatar;
    /// `listener` is told the result.
    #[must_use]
    pub fn request_picture(
        &self,
        address: String,
        listener: Box<dyn ImageListener>,
    ) -> Arc<ImageTicket> {
        self.spawn(listener, move |services| async move {
            services.picture(address).await
        })
    }

    /// Loads the preview `key`; `listener` is told the result.
    #[must_use]
    pub fn request_preview(
        &self,
        key: PreviewKey,
        listener: Box<dyn ImageListener>,
    ) -> Arc<ImageTicket> {
        self.spawn(listener, move |services| async move {
            services.images.loader().load(&key.request()).await
        })
    }

    /// Loads the previews `keys` into the disk cache, for the places the
    /// grid is about to show.
    pub fn prefetch_previews(&self, keys: Vec<PreviewKey>) {
        let Some(services) = self.services() else {
            return;
        };
        for key in keys {
            let work = Arc::clone(&services);
            services.handle().spawn(async move {
                let _ = work
                    .images
                    .loader()
                    .load(&key.request().just_download())
                    .await;
            });
        }
    }

    /// Loads the thumbnails `keys` into the disk cache, for the places the
    /// list is about to show.
    pub fn prefetch(&self, keys: Vec<ThumbnailKey>) {
        let Some(services) = self.services() else {
            return;
        };
        for key in keys {
            let work = Arc::clone(&services);
            services.handle().spawn(async move {
                let request = cover(&work, &key).just_download();
                let _ = work.images.loader().load(&request).await;
            });
        }
    }

    /// The bytes of decoded images the UI's memory cache may hold.
    #[must_use]
    pub fn memory_budget(&self) -> u64 {
        self.services()
            .map_or(0, |services| services.images.memory_budget().bytes)
    }
}

fn cover(services: &Services, key: &ThumbnailKey) -> ehviewer_thumbnail::request::Request {
    let ex_hentai = matches!(
        services.data.settings().gallery_site(),
        Ok(ehviewer_net::gallery::GallerySite::ExHentai)
    );
    services.images.cover(&key.key, key.gid, ex_hentai)
}

/// Tells `listener` the result of its request, unless that is cancelled.
fn deliver_unless(
    cancelled: &AtomicBool,
    loaded: Result<Option<Arc<Image>>, Error>,
    listener: &dyn ImageListener,
) {
    if !cancelled.load(Ordering::Acquire) {
        deliver(loaded, listener);
    }
}

fn deliver(loaded: Result<Option<Arc<Image>>, Error>, listener: &dyn ImageListener) {
    let message = match loaded {
        Ok(Some(image)) if lend(&image, 0, |pixels| listener.loaded(pixels)) => return,
        Ok(_) => "the image has no pixels".to_owned(),
        Err(error) => error.to_string(),
    };
    listener.failed(ImageFailure::Failed { message });
}

/// Calls `take` with the pixels of frame `frame` of `image`, which stay
/// readable while it runs; false, without the call, when the image holds no
/// such frame.
pub(super) fn lend(image: &Image, frame: usize, take: impl FnOnce(PixelBuffer)) -> bool {
    let Some(content) = image.content() else {
        return false;
    };
    let Some(pixels) = buffer(&content, frame) else {
        return false;
    };
    take(pixels);
    true
}

/// Calls `take` with the pixels of frame `frame` of `image`'s animation, as
/// [`lend`] does. A frame the image does not keep is decoded now, on the
/// calling thread; false, without the call, when it cannot be.
pub(super) fn lend_frame(image: &Image, frame: usize, take: impl FnOnce(PixelBuffer)) -> bool {
    let Some(content) = image.content() else {
        return false;
    };
    let Some(playback) = &content.playback else {
        return lend(image, frame, take);
    };
    let mut taken = false;
    playback.frame(frame, |rgba| {
        if let Some(pixels) = pixels(&content, rgba) {
            take(pixels);
            taken = true;
        }
    });
    taken
}

/// Where frame `frame` of `content` is, valid while `content` is borrowed;
/// `None` for a missing frame and for one whose bytes do not match the size,
/// which the platform reads by.
pub(super) fn buffer(content: &Content, frame: usize) -> Option<PixelBuffer> {
    pixels(content, &content.frames.get(frame)?.rgba)
}

fn pixels(content: &Content, rgba: &[u8]) -> Option<PixelBuffer> {
    let bytes = u64::from(content.width) * u64::from(content.height) * 4;
    (bytes > 0 && u64::try_from(rgba.len()).ok() == Some(bytes)).then(|| PixelBuffer {
        width: content.width,
        height: content.height,
        address: rgba.as_ptr().addr() as u64,
    })
}

#[cfg(test)]
mod tests;
