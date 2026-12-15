//! The current page, the slider, taps and keys.

use ehviewer_domain::reader_navigation::{
    DoubleTap, Key, Step, double_tap, key_step, page_target, pans, tap,
};

use super::{Flag, Move, ReaderModel, Scroll};

impl ReaderModel {
    /// Requests page `index` from the loader, with the pages it preloads, and
    /// follows its state.
    fn request(&mut self, index: usize) {
        let changes = self.changes.clone();
        let Some(open) = self.reading_mut() else {
            return;
        };
        if let Err(error) = open.loader.request(index) {
            log::warn!("page {index} cannot be requested: {error}");
            return;
        }
        if open.watched.insert(index) {
            let mut status = open.loader.pages()[index].subscribe();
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

    /// The viewer shows page `index`. The page is requested; while the slider
    /// follows the viewer it moves to the page, the loader records it as the
    /// page to continue from and the bars hide.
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
        self.request(index);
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
