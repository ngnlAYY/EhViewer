//! The cover taken from a gallery's first page.
//!
//! The page is decoded from its full size, so the shrunk cover is stored in the
//! disk cache under the digest of the page's bytes: a changed page is another
//! entry. Few pages decode at a time, as each holds its full pixels.

use std::io;
use std::sync::Arc;

use ehviewer_reader::decode::{DecodeOptions, decode_with};
use ehviewer_reader::picture::{Content, Image, Size};
use ehviewer_spider::Directory;
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder as _};
use sha1::{Digest, Sha1};

use super::decode::options;
use super::{Shared, blocking};
use crate::disk::Stored;
use crate::error::Error;
use crate::request::Request;

/// How many first pages decode at a time.
pub(super) const COVER_DECODES: usize = 2;

impl Shared {
    /// The cover made of the page `name` in `directory`: the stored one, else
    /// the page decoded now.
    pub(super) async fn first_page_cover(
        &self,
        request: &Request,
        directory: Arc<dyn Directory>,
        name: String,
    ) -> Result<Arc<Image>, Error> {
        let disk = self.disk.clone();
        let (page, key, stored) = blocking(move || {
            let page = directory.read_file(&name)?;
            let digest = ehviewer_net::hex(&Sha1::digest(&page));
            let key = format!("first-page-cover:{digest}");
            // An unreadable entry is made again.
            let stored = disk.read(&key).unwrap_or_default();
            Ok::<_, io::Error>((page, key, stored))
        })
        .await?
        .map_err(Error::Storage)?;
        let options = options(self.config.device, request);
        // The stored cover is shrunk already. Its sides are rounded up, so
        // shrinking for the box again could halve it.
        let whole = DecodeOptions {
            target_edge: u32::MAX,
            ..options
        };
        if let Some(Stored::Image(cover)) = stored
            && let Ok(Ok(content)) = blocking(move || decode_with(cover, &whole, None)).await
        {
            return Ok(Image::new(content));
        }
        // The semaphore is never closed. The permit goes with the work, which a
        // dropped request does not stop.
        let permit = Arc::clone(&self.covers).acquire_owned().await.ok();
        let platform = self.platform.clone();
        let disk = self.disk.clone();
        blocking(move || {
            let _permit = permit;
            let content = decode_with(page, &options, platform.as_deref())?;
            // The page serves as the cover whether or not it can be stored.
            if let Some(cover) = encoded(&content)
                && let Err(error) = disk.write(&key, 200, &cover)
            {
                log::warn!("the cover is not stored: {error}");
            }
            Ok::<_, Error>(Image::new(content))
        })
        .await?
    }
}

/// The PNG of a cover worth storing: one that was shrunk, and is opaque, as
/// PNG holds straight colors and the pixels of a translucent one are
/// premultiplied.
fn encoded(content: &Content) -> Option<Vec<u8>> {
    let size = Size {
        width: content.width,
        height: content.height,
    };
    let pixels = &content.frames.first()?.rgba;
    if content.source == size
        || pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] != u8::MAX)
    {
        return None;
    }
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(pixels, size.width, size.height, ExtendedColorType::Rgba8)
        .ok()?;
    Some(png)
}
