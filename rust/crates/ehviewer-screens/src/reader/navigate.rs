//! The current page, the slider, taps, keys and the mouse wheel.

use ehviewer_domain::reader_navigation::{
    DoubleTap, Key, Side, Step, double_tap, key_step, page_target, pans, tap,
};

use std::sync::Arc;

use ehviewer_reader::page::{Page, PageStatus};
use ehviewer_reader::picture::Image;

use super::{Flag, Move, ReaderModel, Scroll};

impl ReaderModel {
    /// Requests page `index` from the loader, with the pages it preloads, and
    /// follows its state.
    pub(super) fn request(&mut self, index: usize) {
        let changes = self.changes.clone();
        let Some(open) = self.reading_mut() else {
            return;
        };
        // The subscription starts before the request, so a state the request
        // reaches at once still counts as a change.
        let status = if open.watched.contains(&index) {
            None
        } else {
            open.loader.pages().get(index).map(Page::subscribe)
        };
        if let Err(error) = open.loader.request(index) {
            log::warn!("page {index} cannot be requested: {error}");
            return;
        }
        if let Some(mut status) = status {
            open.watched.insert(index);
            let handle = self.handle.clone();
            self.watchers.spawn_on(
                async move {
                    while status.changed().await.is_ok() {
                        changes.bump();
                    }
                },
                &handle,
            );
        }
    }

    /// Page `index` entered the viewer, or lost its image while there: the
    /// loader is asked for it and the pages it preloads around it, and holds
    /// the page for the viewer until [`page_released`](Self::page_released).
    pub fn page_visible(&mut self, index: usize) {
        self.request(index);
    }

    /// Pins page `index`'s image `image` for the viewer, or `None` while the
    /// page does not show that image. The image stays pinned, so the page
    /// cache cannot free its pixels, until [`image_released`](Self::image_released)
    /// or [`page_released`](Self::page_released).
    pub fn pin_image(&mut self, index: usize, image_id: u64) -> bool {
        let Some(open) = self.reading_mut() else {
            return false;
        };
        let image = match open.loader.pages().get(index).map(Page::status) {
            Some(PageStatus::Ready(image)) if image.id() == image_id => image,
            _ => return false,
        };
        if open
            .pins
            .get(&index)
            .is_some_and(|pin| Arc::ptr_eq(pin.image(), &image))
        {
            return true;
        }
        let Some(pin) = image.pin() else {
            open.loader.reset_released(index, &image);
            return false;
        };
        if let Some(old) = open.pins.insert(index, pin) {
            open.loader.release_pin(index, old);
        }
        true
    }

    /// Page `index`'s image `image` while the viewer holds its pin, or `None`
    /// once the page shows another image or the pin is gone.
    #[must_use]
    pub fn pinned_image(&self, index: usize, image: u64) -> Option<Arc<Image>> {
        let open = self.reading_ref()?;
        let PageStatus::Ready(shown) = open.loader.pages().get(index)?.status() else {
            return None;
        };
        if shown.id() != image {
            return None;
        }
        let pin = open.pins.get(&index)?;
        Arc::ptr_eq(pin.image(), &shown).then_some(shown)
    }

    /// The decoded image of page `index` for the viewer to draw, or `None`
    /// while the page has none. The image stays pinned as
    /// [`pin_image`](Self::pin_image) says.
    pub fn page_image(&mut self, index: usize) -> Option<Arc<Image>> {
        let image = {
            let open = self.reading_ref()?;
            let PageStatus::Ready(image) = open.loader.pages().get(index)?.status() else {
                return None;
            };
            image
        };
        self.pin_image(index, image.id()).then_some(image)
    }

    /// The viewer stopped drawing image `image` of page `index`, which stays
    /// in the viewer: the image is released. A page that holds another image
    /// keeps it.
    pub fn image_released(&mut self, index: usize, image: u64) {
        let Some(open) = self.reading_mut() else {
            return;
        };
        if open
            .pins
            .get(&index)
            .is_some_and(|pin| pin.image().id() == image)
            && let Some(pin) = open.pins.remove(&index)
        {
            open.loader.release_pin(index, pin);
        }
    }

    /// Page `index` left the viewer: its image is released and the loader
    /// stops holding the page.
    pub fn page_released(&mut self, index: usize) {
        let Some(open) = self.reading_mut() else {
            return;
        };
        if let Some(pin) = open.pins.remove(&index) {
            open.loader.release_pin(index, pin);
        }
        open.loader.cancel_request(index);
    }

    /// The viewer shows page `index`: while the slider follows the viewer it
    /// moves to the page, the loader records it as the page to continue from
    /// and the bars hide. The pages load as they enter the viewer
    /// ([`page_visible`](Self::page_visible)).
    pub fn page_shown(&mut self, index: usize) {
        let Some(open) = self.reading_mut() else {
            return;
        };
        if index >= open.loader.size() {
            return;
        }
        open.shown = index;
        if open.follows {
            open.slider = index + 1;
            open.loader.set_start_page(index);
            if open.bars {
                self.set_bars(false);
            }
        }
        self.changes.bump();
    }

    /// The slider was dragged to `value` (from one): the viewer is asked to
    /// show the page and the slider stops following the viewer.
    pub fn slider_to(&mut self, value: usize) {
        let Some(open) = self.reading_mut() else {
            return;
        };
        open.follows = false;
        open.slider = value.clamp(1, open.loader.size());
        let index = open.slider - 1;
        open.loader.set_start_page(index);
        self.moves.push(Move::To(index));
        self.changes.bump();
    }

    /// A touch ended: the slider follows the viewer again and the navigation
    /// overlay goes.
    pub fn touch_released(&mut self) {
        if let Some(open) = self.reading_mut() {
            open.follows = true;
            open.overlay = false;
        }
        self.changes.bump();
    }

    /// What the viewer is asked to do, since the last call.
    pub fn take_moves(&mut self) -> Vec<Move> {
        std::mem::take(&mut self.moves)
    }

    /// Shows or hides the app bars.
    pub fn toggle_bars(&mut self) {
        let shown = self.reading_ref().is_some_and(|open| open.bars);
        self.set_bars(!shown);
    }

    pub(super) fn set_bars(&mut self, visible: bool) {
        if let Some(open) = self.reading_mut() {
            open.bars = visible;
            self.apply_bars();
            self.changes.bump();
        }
    }

    fn step(&mut self, step: Step) {
        let Some(open) = self.reading_ref() else {
            return;
        };
        let movement = if open.mode.is_continuous() {
            Some(Move::Scroll(match step {
                Step::Previous => Scroll::Up,
                Step::Next => Scroll::Down,
            }))
        } else {
            let current = i32::try_from(open.shown).unwrap_or(i32::MAX);
            let count = i32::try_from(open.loader.size()).unwrap_or(i32::MAX);
            page_target(current, count, step)
                .and_then(|target| usize::try_from(target).ok())
                .map(Move::To)
        };
        self.moves.extend(movement);
    }

    /// The side a tap at (`x`, `y`), as fractions of the viewer, pans the shown
    /// page toward, or `None` when the tap does not name one.
    #[must_use]
    pub fn pan_side(&self, x: f32, y: f32) -> Option<Side> {
        let open = self.reading_ref()?;
        let mode = open.mode;
        tap(
            x,
            y,
            &self.regions(mode),
            mode.is_right_to_left(),
            mode.is_continuous(),
        )
        .ok()
        .and_then(|tapped| tapped.pan)
    }

    /// A tap at (`x`, `y`), as fractions of the viewer. `pan_remaining` is how
    /// far the shown page can still pan toward the side the tap names, or
    /// `None` when it cannot pan.
    pub fn tap(&mut self, x: f32, y: f32, pan_remaining: Option<f32>) {
        let Some(open) = self.reading_ref() else {
            return;
        };
        let mode = open.mode;
        let regions = self.regions(mode);
        let Ok(tapped) = tap(
            x,
            y,
            &regions,
            mode.is_right_to_left(),
            mode.is_continuous(),
        ) else {
            return;
        };
        match (tapped.step, tapped.pan) {
            (None, _) => self.toggle_bars(),
            (Some(_), Some(side))
                if self.settings.flag(Flag::NavigateToPan) && pans(pan_remaining) =>
            {
                self.moves.push(Move::Pan(side));
            }
            (Some(step), _) => self.step(step),
        }
        self.changes.bump();
    }

    /// A key; true when the reader took it. The volume keys turn pages while
    /// they are enabled and the app bars are hidden.
    pub fn key(&mut self, key: Key, down: bool) -> bool {
        let Some(open) = self.reading_ref() else {
            return false;
        };
        let volume = self.settings.flag(Flag::VolumeKeys) && !open.bars;
        let inverted = self.settings.flag(Flag::VolumeKeysInverted);
        let Some(step) = key_step(key, down, volume, inverted) else {
            return false;
        };
        self.step(step);
        self.changes.bump();
        true
    }

    /// A turn of the mouse wheel, towards the last page when `down`: a pager
    /// turns one page, as a key does; a continuous reader scrolls by itself.
    pub fn wheel(&mut self, down: bool) {
        if self
            .reading_ref()
            .is_none_or(|open| open.mode.is_continuous())
        {
            return;
        }
        self.step(if down { Step::Next } else { Step::Previous });
        self.changes.bump();
    }

    /// What a double tap does, given how far the shown page is zoomed (`None`
    /// while it cannot be).
    #[must_use]
    pub fn double_tap(&self, zoom_fraction: Option<f32>) -> DoubleTap {
        double_tap(self.settings.flag(Flag::DoubleTapToZoom), zoom_fraction)
    }

    /// Fetches page `index` again, the original image when `original` is set.
    pub fn retry(&mut self, index: usize, original: bool) {
        let Some(open) = self.reading_ref() else {
            return;
        };
        if let Err(error) = open.loader.retry_page(index, original) {
            log::warn!("page {index} cannot be retried: {error}");
        }
        self.request(index);
        self.changes.bump();
    }
}
