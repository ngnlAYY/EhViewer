//! The full rendition of a page a viewer zooms into, decoded outside the
//! cache, the desk and the decode slots.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ehviewer_image::decode::Rendition;
use ehviewer_image::picture::{Content, Image};
use ehviewer_locks::Locked;

use super::{Inner, PageLoader};
use crate::page::PageStatus;

/// The calls for sharper images, of which one decodes at a time.
#[derive(Default)]
pub(super) struct Sharper {
    /// Raised by every call and by [`PageLoader::forget_sharper`]: a call is
    /// wanted while this is still the number it took.
    latest: AtomicU64,
    turn: Mutex<()>,
}

impl Sharper {
    fn raise(&self) -> u64 {
        self.latest.fetch_add(1, Ordering::SeqCst) + 1
    }
}

impl PageLoader {
    /// The [full rendition](Rendition::Full) of page `index`, which shows
    /// image `image_id` with fewer pixels than that. Blocks while it decodes,
    /// and while an earlier call does.
    ///
    /// A newer call, or [`PageLoader::forget_sharper`], ends the older ones:
    /// one that waits returns without decoding and one that decodes drops its
    /// result. `None` also when the loader is closed, the page is not held,
    /// it does not show image `image_id`, that image is not
    /// [sharper](Image::sharper) elsewhere, or the page cannot be read or
    /// decoded. The page and the cache stay as they are.
    #[must_use]
    pub fn sharper(&self, index: usize, image_id: u64) -> Option<Content> {
        let inner = &self.inner;
        let call = inner.sharper.raise();
        let _turn = inner.sharper.turn.locked();
        let image = inner.sharpens(call, index, image_id)?;
        let content = catch_unwind(AssertUnwindSafe(|| inner.decode_full(index))).ok()??;
        inner.sharpens(call, index, image_id)?;
        // Other bytes or another border crop give another picture.
        let size = (content.width, content.height);
        let layout = image.layout();
        (size == (layout.width, layout.height)).then_some(content)
    }

    /// No viewer wants a sharper image any more: the calls of
    /// [`PageLoader::sharper`] that have not returned give `None`.
    pub fn forget_sharper(&self) {
        self.inner.sharper.raise();
    }
}

impl Inner {
    /// The image of page `index` that call `call` is still to sharpen.
    fn sharpens(&self, call: u64, index: usize, image_id: u64) -> Option<Arc<Image>> {
        if self.sharper.latest.load(Ordering::SeqCst) != call
            || self.closed.load(Ordering::SeqCst)
            || !self.desk.locked().holds(index)
        {
            return None;
        }
        match self.pages.get(index)?.status() {
            PageStatus::Ready(image) if image.id() == image_id && image.sharper() => Some(image),
            _ => None,
        }
    }

    fn decode_full(&self, index: usize) -> Option<Content> {
        let bytes = self
            .source
            .open(index)
            .map_err(|error| log::debug!("page {index} cannot be read again: {}", error.kind()))
            .ok()?;
        self.decoder
            .decode(bytes, Rendition::Full)
            .map_err(|error| log::debug!("page {index} cannot be sharpened: {error}"))
            .ok()
    }
}

#[cfg(test)]
mod tests;
