//! Images for the UI: the thumbnail loader's results as decoded pixels.
//!
//! The Rust core fetches, caches on disk and decodes every thumbnail; the UI
//! asks for one by its key and the listener answers with the decoded pixels
//! or the reason it failed. The decoded image is not kept in the core's memory
//! cache: the UI keeps the pixels it shows in its own cache, of the size
//! [`ImageLoader::memory_budget`] reports.

use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};

use ehviewer_domain::contracts::{GalleryPreview, GalleryPreviewKind};
use ehviewer_reader::picture::{Content, Image};
use ehviewer_thumbnail::request::CachePolicy;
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
    /// The key of the preview `request` loads.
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

/// Decoded pixels: four bytes per pixel, red, green, blue and alpha with the
/// colors multiplied by the alpha, row by row.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DecodedImage {
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// The pixels.
    pub rgba: Vec<u8>,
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
    /// The image loaded.
    fn loaded(&self, image: DecodedImage);

    /// The image did not load.
    fn failed(&self, failure: ImageFailure);
}

/// A request in progress.
#[derive(uniffi::Object)]
pub struct ImageTicket {
    task: Mutex<Option<JoinHandle<()>>>,
}

#[uniffi::export]
impl ImageTicket {
    /// Stops the request; its listener is not called.
    pub fn cancel(&self) {
        if let Some(task) = self
            .task
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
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
        Fut: Future<Output = Result<DecodedImage, ImageFailure>> + Send + 'static,
    {
        let task = if let Some(services) = self.services() {
            let work = Arc::clone(&services);
            Some(services.handle().spawn(async move {
                match load(work).await {
                    Ok(image) => listener.loaded(image),
                    Err(failure) => listener.failed(failure),
                }
            }))
        } else {
            listener.failed(ImageFailure::Unavailable);
            None
        };
        Arc::new(ImageTicket {
            task: Mutex::new(task),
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
            decode(&services, &cover(&services, &key)).await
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
            let mut request = ehviewer_thumbnail::request::Request::url(address);
            request.memory_policy = CachePolicy::DISABLED;
            decode(&services, &request).await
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
            let mut request = key.request();
            request.memory_policy = CachePolicy::DISABLED;
            decode(&services, &request).await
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
            // The task ends with the download; nothing waits for it.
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
            // The task ends with the download; nothing waits for it.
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

    /// The platform's memory pressure at Android trim `level`.
    pub fn trim_memory(&self, level: u32) {
        if let Some(services) = self.services() {
            services.images.loader().trim_memory(level);
        }
    }
}

fn cover(services: &Services, key: &ThumbnailKey) -> ehviewer_thumbnail::request::Request {
    let ex_hentai = matches!(
        services.data.settings().gallery_site(),
        Ok(ehviewer_net::gallery::GallerySite::ExHentai)
    );
    let mut request = services.images.cover(&key.key, key.gid, ex_hentai);
    request.memory_policy = CachePolicy::DISABLED;
    request
}

async fn decode(
    services: &Services,
    request: &ehviewer_thumbnail::request::Request,
) -> Result<DecodedImage, ImageFailure> {
    let loaded = services
        .images
        .loader()
        .load(request)
        .await
        .map_err(|failed| ImageFailure::Failed {
            message: failed.to_string(),
        })?;
    let Some(decoded) = loaded.image.and_then(|image| owned_pixels(image, 0)) else {
        return Err(ImageFailure::Failed {
            message: "the image has no pixels".to_owned(),
        });
    };
    Ok(decoded)
}

/// The pixels of frame `frame` of `image`, copied.
pub(super) fn pixels(image: &Image, frame: usize) -> Option<DecodedImage> {
    let content = image.content()?;
    copied(&content, frame)
}

/// The pixels of frame `frame` of `image`, moved out of the image when nothing
/// else holds it and copied otherwise.
pub(super) fn owned_pixels(image: Arc<Image>, frame: usize) -> Option<DecodedImage> {
    let content = image.content()?;
    drop(image);
    match Arc::try_unwrap(content) {
        Ok(content) => {
            let (width, height) = (content.width, content.height);
            let rgba = content.frames.into_iter().nth(frame)?.rgba;
            Some(DecodedImage {
                width,
                height,
                rgba,
            })
        }
        Err(shared) => copied(&shared, frame),
    }
}

fn copied(content: &Content, frame: usize) -> Option<DecodedImage> {
    Some(DecodedImage {
        width: content.width,
        height: content.height,
        rgba: content.frames.get(frame)?.rgba.clone(),
    })
}
