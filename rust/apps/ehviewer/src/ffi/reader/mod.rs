//! The surface of the reader screen: a gallery's or an archive's pages.
//!
//! The loader of `ehviewer-reader` fetches a page and has `ehviewer-image`
//! decode it (shrunk by a power of two to the display's target box), and the
//! snapshot says which pages are ready and how long the frames of an animated
//! one show; it carries only the pages that changed since the ones its caller
//! holds. The pixels of a still page go to the platform's
//! [`PageRenderer`] as the decode ends, and the viewer draws what the
//! platform keeps. The pixels of any other page stay in Rust: the viewer
//! pins the image of a page it draws with [`Reader::pin_image`], borrows its
//! pixels with [`Reader::page_pixels`] and the other frames of an animation
//! with [`Reader::page_frame`], and gives the image back with
//! [`Reader::image_released`] or, when the page leaves the viewer, with
//! [`Reader::page_released`].
//!
//! The viewer tells its size with [`Reader::viewport`], before it asks for a
//! page, and a large still page is decoded with what it draws at rest. A page
//! it draws wider than those pixels has a sharper image, which
//! [`Reader::page_sharper`] decodes and lends without keeping it.

mod convert;
mod records;
mod renderer;
mod texts;

use std::sync::Arc;

use ehviewer_domain::reader_navigation::{DoubleTap, Side, pager_direction};
use ehviewer_image::picture::{Residency, Size};
use ehviewer_screens::reader::{ReaderModel, Setting};

use super::access::{Access, widen};
use super::images::{PixelBuffer, PixelSink, buffer, lend, lend_frame};
use super::shell::Shell;

pub use records::{
    NavRegion, NavZone, OverlayBlend, OverlayColor, PageSize, PageState, PagerLayout, ReaderBody,
    ReaderChoice, ReaderDialog, ReaderDoubleTap, ReaderFlag, ReaderKey, ReaderMode, ReaderMove,
    ReaderPage, ReaderSettingsPage, ReaderSettingsView, ReadingSnapshot,
};
pub use renderer::PageRenderer;
pub(crate) use renderer::Platform;
pub use texts::{ChoiceLabel, ReaderOptions, ReaderTexts};

/// What the reader screen shows.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ReaderSnapshot {
    /// The pages, or what stands in their place.
    pub body: ReaderBody,
    /// The dialog or sheet that is open.
    pub dialog: Option<ReaderDialog>,
    /// The message to show once, in the shell's locale.
    pub notice: Option<String>,
    /// The reader's stored settings.
    pub settings: ReaderSettingsView,
}

/// The receiver of the sharper image of a page, lent while the call of
/// [`Reader::page_sharper`] runs.
#[uniffi::export(callback_interface)]
pub trait SharperSink: Send + Sync {
    /// Takes the pixels; `pixels` is readable until this call returns.
    /// `hardware` says the image is small enough to live in a texture.
    fn pixels(&self, pixels: PixelBuffer, hardware: bool);
}

/// The handle of one reader entry of the back stack: a gallery or an archive.
#[derive(uniffi::Object)]
pub struct Reader {
    access: Access,
}

impl Reader {
    fn write<R>(&self, input: impl FnOnce(&mut ReaderModel) -> R) -> Option<R> {
        self.access.write(input)
    }
}

#[uniffi::export]
impl Reader {
    /// The handle of the reader at entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// What the screen shows to a caller that holds the pages at revision
    /// `held`, 0 for none; `None` when the entry left the stack or is not a
    /// reader.
    #[must_use]
    pub fn snapshot(&self, held: u64) -> Option<ReaderSnapshot> {
        let sdk = self.access.sdk();
        self.access
            .snapshot_rows(held, |model: &ReaderModel, catalog, _, held| {
                convert::snapshot(model, catalog, held, sdk)
            })
    }

    /// The texts of the screen in the shell's locale.
    #[must_use]
    pub fn texts(&self) -> ReaderTexts {
        texts::texts(self.access.catalog(), self.access.sdk())
    }

    /// How the pager lays out its pages given the platform's layout
    /// direction.
    #[must_use]
    pub fn pager_layout(&self, rtl: bool, system_rtl: bool, vertical: bool) -> PagerLayout {
        let layout = pager_direction(rtl, system_rtl, vertical);
        PagerLayout {
            rtl: layout.rtl,
            reverse_layout: layout.reverse_layout,
        }
    }

    /// The viewer draws the pages in `width` by `height` pixels. Told before
    /// the first page is asked for and again when it changes; no page is
    /// loaded again for it.
    pub fn viewport(&self, width: u32, height: u32) {
        self.write(|model| model.set_viewport(Size { width, height }));
    }

    /// Decodes every pixel of page `index`, which shows the sharper image
    /// `image`, and lends them to `sink`; blocks while it decodes, so it is
    /// not called on the main thread. False, without a call to `sink`, when
    /// the page is not held or shows another image, a newer call or
    /// [`forget_sharper`](Self::forget_sharper) ended this one, or the page
    /// cannot be decoded.
    #[must_use]
    #[allow(
        clippy::needless_pass_by_value,
        reason = "the binding hands the sink over by value"
    )]
    pub fn page_sharper(&self, index: u32, image: u64, sink: Box<dyn SharperSink>) -> bool {
        // The model is free again before the decode.
        let Some(Some(loader)) = self.access.read(ReaderModel::loader) else {
            return false;
        };
        let Some(content) = loader.sharper(widen(index), image) else {
            return false;
        };
        let Some(pixels) = buffer(&content, 0) else {
            return false;
        };
        sink.pixels(pixels, content.residency == Residency::Hardware);
        true
    }

    /// The viewer wants no sharper image any more: the calls of
    /// [`page_sharper`](Self::page_sharper) that have not lent their pixels
    /// end without them.
    pub fn forget_sharper(&self) {
        if let Some(Some(loader)) = self.access.read(ReaderModel::loader) {
            loader.forget_sharper();
        }
    }

    /// Page `index` entered the viewer, or lost its image while there: the
    /// loader fetches it and the pages around it.
    pub fn page_visible(&self, index: u32) {
        self.write(|model| model.page_visible(widen(index)));
    }

    /// Pins page `index`'s image `image` for the viewer without copying its
    /// pixels. The page cache cannot free the image until
    /// [`image_released`](Self::image_released) or [`page_released`](Self::page_released).
    #[must_use]
    pub fn pin_image(&self, index: u32, image: u64) -> bool {
        self.write(|model| model.pin_image(widen(index), image))
            .unwrap_or(false)
    }

    /// Lends `sink` the decoded pixels of page `index`'s image `image` while
    /// the viewer holds its pin; false, without a call to `sink`, otherwise.
    #[must_use]
    #[allow(
        clippy::needless_pass_by_value,
        reason = "the binding hands the sink over by value"
    )]
    pub fn page_pixels(&self, index: u32, image: u64, sink: Box<dyn PixelSink>) -> bool {
        let Some(Some(shown)) = self
            .access
            .read(|model: &ReaderModel| model.pinned_image(widen(index), image))
        else {
            return false;
        };
        lend(&shown, 0, |pixels| sink.pixels(pixels))
    }

    /// Lends `sink` the pixels of frame `frame` of page `index`'s animation;
    /// false, without a call to `sink`, unless the viewer holds the pin of
    /// the page's image `image`, and for a frame the animation does not have
    /// or cannot decode. A frame of a long animation is decoded on the calling
    /// thread, which should not be the main one; frames asked for in order
    /// cost one decode each.
    #[must_use]
    #[allow(
        clippy::needless_pass_by_value,
        reason = "the binding hands the sink over by value"
    )]
    pub fn page_frame(&self, index: u32, image: u64, frame: u32, sink: Box<dyn PixelSink>) -> bool {
        let Some(Some(shown)) = self
            .access
            .read(|model: &ReaderModel| model.pinned_image(widen(index), image))
        else {
            return false;
        };
        lend_frame(&shown, widen(frame), |pixels| sink.pixels(pixels))
    }

    /// The viewer stopped drawing image `image` of page `index`, which stays
    /// in the viewer.
    pub fn image_released(&self, index: u32, image: u64) {
        self.write(|model| model.image_released(widen(index), image));
    }

    /// Page `index` left the viewer: its image is given back and the loader
    /// stops holding the page.
    pub fn page_released(&self, index: u32) {
        self.write(|model| model.page_released(widen(index)));
    }

    /// The viewer shows page `index` (from zero).
    pub fn page_shown(&self, index: u32) {
        self.write(|model| model.page_shown(widen(index)));
    }

    /// The slider was dragged to `value` (from one).
    pub fn slider_to(&self, value: u32) {
        self.write(|model| model.slider_to(widen(value)));
    }

    /// A touch ended.
    pub fn touch_released(&self) {
        self.write(ReaderModel::touch_released);
    }

    /// What the viewer is asked to do since the last call.
    #[must_use]
    pub fn take_moves(&self) -> Vec<ReaderMove> {
        self.write(|model| model.take_moves().into_iter().map(Into::into).collect())
            .unwrap_or_default()
    }

    /// A tap at (`x`, `y`), as fractions of the viewer. `remaining_left` and
    /// `remaining_right` are how far the shown page can still pan toward each
    /// side, or `None` while it cannot pan; the tap reads the one of the side
    /// it names.
    pub fn tap(&self, x: f32, y: f32, remaining_left: Option<f32>, remaining_right: Option<f32>) {
        self.write(|model| {
            let remaining = match model.pan_side(x, y) {
                Some(Side::Left) => remaining_left,
                Some(Side::Right) => remaining_right,
                None => None,
            };
            model.tap(x, y, remaining);
        });
    }

    /// A key; true when the reader took it.
    #[must_use]
    pub fn key(&self, key: ReaderKey, down: bool) -> bool {
        self.write(|model| model.key(key.into(), down))
            .unwrap_or(false)
    }

    /// A turn of the mouse wheel over the pager, towards the last page when
    /// `down`.
    pub fn wheel(&self, down: bool) {
        self.write(|model| model.wheel(down));
    }

    /// What a double tap does given how far the shown page is zoomed.
    #[must_use]
    pub fn double_tap(&self, zoom_fraction: Option<f32>) -> ReaderDoubleTap {
        self.access
            .read(
                |model: &ReaderModel| match model.double_tap(zoom_fraction) {
                    DoubleTap::Ignore => ReaderDoubleTap::Ignore,
                    DoubleTap::ResetZoom => ReaderDoubleTap::ResetZoom,
                    DoubleTap::ZoomIn => ReaderDoubleTap::ZoomIn,
                },
            )
            .unwrap_or(ReaderDoubleTap::Ignore)
    }

    /// Fetches page `index` again, the original image when `original` is set.
    pub fn retry(&self, index: u32, original: bool) {
        self.write(|model| model.retry(widen(index), original));
    }

    /// The password dialog's button.
    pub fn password_entered(&self, password: &str) {
        self.write(|model| model.password_entered(password));
    }

    /// The password dialog was dismissed: the reader leaves.
    pub fn password_dismissed(&self) {
        self.write(ReaderModel::password_dismissed);
    }

    /// Stores a switch and applies its effect.
    pub fn set_flag(&self, flag: ReaderFlag, on: bool) {
        self.write(|model| model.set(Setting::Flag(flag.into(), on)));
    }

    /// Stores a number and applies its effect.
    pub fn set_choice(&self, choice: ReaderChoice, value: i32) {
        self.write(|model| model.set(Setting::Choice(choice.into(), value)));
    }

    /// Opens the settings sheet.
    pub fn open_settings(&self) {
        self.write(ReaderModel::open_settings);
    }

    /// The settings sheet shows `page`.
    pub fn settings_page(&self, page: ReaderSettingsPage) {
        self.write(|model| model.settings_page(page.into()));
    }

    /// The sheet or dialog was dismissed.
    pub fn dismiss_dialog(&self) {
        self.write(ReaderModel::dismiss_dialog);
    }

    /// A long tap on page `index`: its actions open.
    pub fn page_pressed(&self, index: u32) {
        self.write(|model| model.page_pressed(widen(index)));
    }

    /// Shares page `index`.
    pub fn share(&self, index: u32) {
        self.write(|model| model.share(widen(index)));
    }

    /// Copies page `index` to the clipboard.
    pub fn copy(&self, index: u32) {
        self.write(|model| model.copy(widen(index)));
    }

    /// Saves page `index` to the pictures.
    pub fn save(&self, index: u32) {
        self.write(|model| model.save(widen(index)));
    }

    /// Saves page `index` to a document the user picks.
    pub fn save_to(&self, index: u32) {
        self.write(|model| model.save_to(widen(index)));
    }

    /// The message was read.
    pub fn dismiss_notice(&self) {
        self.write(ReaderModel::dismiss_notice);
    }
}

#[cfg(test)]
mod convert_tests;
#[cfg(test)]
mod tests;
