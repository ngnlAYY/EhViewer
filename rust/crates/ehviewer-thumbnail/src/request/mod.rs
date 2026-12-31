//! The typed image request.
//!
//! A [`Request`] names what to load: the URL, the key of the disk cache,
//! whether the bytes are decoded, the clip a renderer applies and the download
//! of the gallery.

use ehviewer_domain::comment_display::display_size;
use ehviewer_domain::contracts::{GalleryPreview, GalleryPreviewKind};
use ehviewer_net::cache_keys::{preview_key, thumb_key, thumb_url};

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
    /// Whether the file of the first page serves as the cover when no thumbnail
    /// file exists.
    pub first_page: bool,
}

/// One image to load.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    /// The URL the bytes come from.
    pub url: String,
    /// The disk cache key; the URL when unset.
    pub disk_key: Option<String>,
    /// What happens to the loaded bytes.
    pub decode: Decode,
    /// The part of the image a sprite preview draws.
    pub clip: Option<Clip>,
    /// The download of the gallery, for its downloaded thumbnail.
    pub download: Option<Download>,
    /// The edge of the box the decoded image has to fill; the original size
    /// when unset.
    pub target_edge: Option<u32>,
}

impl Request {
    /// A request that decodes the image at `url`.
    #[must_use]
    pub fn url(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            disk_key: None,
            decode: Decode::Image,
            clip: None,
            download: None,
            target_edge: None,
        }
    }

    /// A request for a picture at `url` that is drawn in the box a comment
    /// gives its address ([`display_size`]), which is also enough for the
    /// avatar. The image is shrunk for the box's longer side, so neither side
    /// gets smaller than the box's.
    #[must_use]
    pub fn picture(url: impl Into<String>) -> Self {
        let url = url.into();
        let size = display_size(&url);
        Self {
            target_edge: Some(size.width.max(size.height)),
            ..Self::url(url)
        }
    }

    /// The cover of a gallery stored under `key`, for the selected site. The
    /// disk key is `key`; `download` is the gallery's download, when it has one.
    #[must_use]
    pub fn gallery(key: &str, ex_hentai: bool, download: Option<Download>) -> Self {
        Self {
            disk_key: Some(key.to_owned()),
            download,
            ..Self::url(thumb_url(key, ex_hentai))
        }
    }

    /// A preview of the detail page. The disk key names the image: the timed
    /// key of a sprite, or the thumbnail key of a standalone preview, so the
    /// previews of one sprite share one fetch. A sprite preview carries its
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
            disk_key: Some(key),
            clip,
            ..Self::url(preview.url.as_str())
        }
    }

    /// This request only warms the disk cache: no decoding.
    #[must_use]
    pub fn just_download(mut self) -> Self {
        self.decode = Decode::Discard;
        self
    }

    /// The key of the disk cache.
    #[must_use]
    pub fn disk_cache_key(&self) -> &str {
        self.disk_key.as_deref().unwrap_or(&self.url)
    }
}

#[cfg(test)]
mod tests;
