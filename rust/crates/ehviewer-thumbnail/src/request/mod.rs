//! The typed image request.
//!
//! A [`Request`] names what to load and how: the URL, the keys of the memory
//! and disk caches, the cache policies, whether the bytes are decoded, the
//! residency and border-crop switches, and the crossfade and clip a renderer
//! applies. Images load at their original size.
//!
//! The constructors set what each place of the application needs:
//! [`Request::gallery`] for the cover of a gallery, [`Request::preview`] for a
//! preview of the detail page, [`Request::url`] for the avatar and
//! [`Request::comment_image`] for images of comments.

use ehviewer_domain::contracts::{GalleryPreview, GalleryPreviewKind};
use ehviewer_net::cache_keys::{preview_key, thumb_key, thumb_url};

/// How long the crossfade into a loaded image lasts, in milliseconds.
pub const CROSSFADE_MILLIS: u32 = 300;

/// The longest side, in pixels, up to which a decoded image may be
/// hardware-resident when the request does not allow hardware directly.
pub const DEFAULT_HARDWARE_THRESHOLD: u32 = 16_384;

/// The smallest width to height ratio of an image a card shows cropped.
pub const CROP_MIN_ASPECT: f32 = 0.5;

/// The largest width to height ratio of an image a card shows cropped.
pub const CROP_MAX_ASPECT: f32 = 0.8;

/// Whether a card shows an image of this size cropped to fill it: its width
/// to height ratio lies within [`CROP_MIN_ASPECT`] and [`CROP_MAX_ASPECT`].
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    reason = "the ratio is a float comparison of pixel counts"
)]
pub fn prefers_crop(width: u32, height: u32) -> bool {
    (CROP_MIN_ASPECT..=CROP_MAX_ASPECT).contains(&(width as f32 / height as f32))
}

/// What one cache does for a request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CachePolicy {
    /// Whether the cache is read.
    pub read: bool,
    /// Whether the cache is written.
    pub write: bool,
}

impl CachePolicy {
    /// Read and write.
    pub const ENABLED: Self = Self {
        read: true,
        write: true,
    };

    /// Neither read nor write.
    pub const DISABLED: Self = Self {
        read: false,
        write: false,
    };
}

/// What happens to the loaded bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decode {
    /// They are decoded into an image.
    Image,
    /// They are only stored in the disk cache.
    Discard,
}

/// The source rectangle of a sprite preview, in pixels of the sprite.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Clip {
    /// The left edge.
    pub x: i32,
    /// The width, one less than the preview's clip width.
    pub width: i32,
    /// The height, one less than the preview's clip height.
    pub height: i32,
}

impl Clip {
    /// Whether a card shows this clip cropped to fill it.
    #[must_use]
    pub fn prefers_crop(&self) -> bool {
        prefers_crop(
            u32::try_from(self.width + 1).unwrap_or(0),
            u32::try_from(self.height + 1).unwrap_or(0),
        )
    }
}

/// The download of a gallery, as far as its thumbnail needs it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Download {
    /// The gallery identifier.
    pub gid: i64,
    /// The name of the download directory; the thumbnail file is used only
    /// when it is not blank.
    pub dirname: Option<String>,
    /// The thumbnail key stored with the download.
    pub stored_key: Option<String>,
    /// Whether the first stored page serves the cover when no thumbnail file
    /// exists.
    pub first_page: bool,
}

/// One image to load.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    /// The URL the bytes come from.
    pub url: String,
    /// The memory cache key; the URL when unset. Requests with a key load one
    /// at a time.
    pub memory_key: Option<String>,
    /// The disk cache key; the URL when unset.
    pub disk_key: Option<String>,
    /// The memory cache policy.
    pub memory_policy: CachePolicy,
    /// The disk cache policy.
    pub disk_policy: CachePolicy,
    /// What happens to the loaded bytes.
    pub decode: Decode,
    /// Whether the image may be hardware-resident whatever its size.
    pub allow_hardware: bool,
    /// The longest side up to which an image is hardware-resident when
    /// `allow_hardware` is off.
    pub hardware_threshold: u32,
    /// Whether a uniform black or white border is cropped away.
    pub crop_border: bool,
    /// The crossfade into the image in milliseconds, unless it came from the
    /// memory cache; `None` shows it at once.
    pub crossfade_millis: Option<u32>,
    /// The part of the image a sprite preview draws.
    pub clip: Option<Clip>,
    /// The download of the gallery, for its downloaded thumbnail.
    pub download: Option<Download>,
}

impl Request {
    /// A request for `url` with the application's defaults: both caches on,
    /// decoded, hardware allowed, no border crop and the crossfade.
    #[must_use]
    pub fn url(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            memory_key: None,
            disk_key: None,
            memory_policy: CachePolicy::ENABLED,
            disk_policy: CachePolicy::ENABLED,
            decode: Decode::Image,
            allow_hardware: true,
            hardware_threshold: DEFAULT_HARDWARE_THRESHOLD,
            crop_border: false,
            crossfade_millis: Some(CROSSFADE_MILLIS),
            clip: None,
            download: None,
        }
    }

    /// An image of a comment: the request for its URL without the crossfade.
    #[must_use]
    pub fn comment_image(url: impl Into<String>) -> Self {
        Self {
            crossfade_millis: None,
            ..Self::url(url)
        }
    }

    /// The cover of a gallery stored under `key`, for the selected site. Both
    /// cache keys are `key`; `download` is the gallery's download, when it
    /// has one.
    #[must_use]
    pub fn gallery(key: &str, ex_hentai: bool, download: Option<Download>) -> Self {
        Self {
            memory_key: Some(key.to_owned()),
            disk_key: Some(key.to_owned()),
            download,
            ..Self::url(thumb_url(key, ex_hentai))
        }
    }

    /// A preview of the detail page. Both cache keys name the image: the
    /// timed key of a sprite, or the thumbnail key of a standalone preview, so
    /// the previews of one sprite share one fetch. A sprite preview carries its
    /// clip.
    #[must_use]
    pub fn preview(preview: &GalleryPreview) -> Self {
        let sprite = preview.kind == GalleryPreviewKind::V2;
        let key = if sprite {
            preview_key(&preview.url)
        } else {
            thumb_key(&preview.url)
        };
        let clip = match (preview.offset_x, preview.clip_width, preview.clip_height) {
            (Some(x), Some(width), Some(height)) if sprite => Some(Clip {
                x,
                width: width.saturating_sub(1),
                height: height.saturating_sub(1),
            }),
            _ => None,
        };
        Self {
            memory_key: Some(key.clone()),
            disk_key: Some(key),
            clip,
            ..Self::url(preview.url.as_str())
        }
    }

    /// This request only warms the disk cache: no memory cache, no decoding.
    #[must_use]
    pub fn just_download(mut self) -> Self {
        self.memory_policy = CachePolicy::DISABLED;
        self.decode = Decode::Discard;
        self
    }

    /// The key of the memory cache, or `None` when the policy disables it.
    #[must_use]
    pub fn memory_cache_key(&self) -> Option<&str> {
        (self.memory_policy != CachePolicy::DISABLED)
            .then(|| self.memory_key.as_deref().unwrap_or(&self.url))
    }

    /// The key of the disk cache.
    #[must_use]
    pub fn disk_cache_key(&self) -> &str {
        self.disk_key.as_deref().unwrap_or(&self.url)
    }
}

#[cfg(test)]
mod tests;
