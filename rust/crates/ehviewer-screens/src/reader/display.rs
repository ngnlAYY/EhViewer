//! How the viewer shows the pages, which the loader decodes them for, and the
//! loader a sharper page is asked of.

use ehviewer_domain::reader_navigation::Mode;
use ehviewer_reader::decode::View;
use ehviewer_reader::loader::PageLoader;
use ehviewer_reader::picture::Size;

use super::{Choice, Flag, ReaderModel};

impl ReaderModel {
    /// The viewer draws the pages in `viewport` pixels. Told before the pages
    /// are open, it counts from the first decode.
    pub fn set_viewport(&mut self, viewport: Size) {
        self.viewport = Some(viewport);
        if let Some(open) = self.reading_ref() {
            open.loader.set_view(self.view_in(open.mode));
        }
    }

    /// The view of the pages in `mode` under the settings.
    pub(super) fn view_in(&self, mode: Mode) -> View {
        View {
            viewport: self.viewport,
            mode,
            scale_type: self.settings.choice(Choice::ImageScaleType),
            landscape_zoom: self.settings.flag(Flag::LandscapeZoom),
        }
    }

    /// The loader of an open reader's pages, for the work that must not hold
    /// the model: [`PageLoader::sharper`] decodes on the calling thread.
    #[must_use]
    pub fn loader(&self) -> Option<PageLoader> {
        self.reading_ref().map(|open| open.loader.clone())
    }
}
