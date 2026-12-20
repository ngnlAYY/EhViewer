//! The action buttons: a tap, hiding them and opening their menu.

use ehviewer_screen_rules::gallery_list as steps;

use super::view::Fab;
use super::{Facts, GalleryListModel};

impl GalleryListModel {
    /// An action button was tapped.
    pub fn fab_tapped(&mut self, fab: Fab) {
        let mode = self.mode();
        self.fab_expanded = false;
        let action = match fab {
            Fab::Shuffle => steps::Action::ShuffleTapped,
            Fab::Refresh => steps::Action::RefreshTapped,
            Fab::GoTo => steps::Action::GoToTapped { mode },
            Fab::LastPage => steps::Action::LastPageTapped { mode },
        };
        self.act(&action, &mut Facts::default());
        self.changes.bump();
    }

    /// Hides or shows the action buttons, as the search bar and scrolling do.
    pub fn set_fab_hidden(&mut self, hidden: bool) {
        if self.fab_hidden != hidden {
            self.fab_hidden = hidden;
            self.changes.bump();
        }
    }

    /// Opens or closes the action buttons' menu.
    pub fn set_fab_expanded(&mut self, expanded: bool) {
        if self.fab_expanded != expanded {
            self.fab_expanded = expanded;
            self.changes.bump();
        }
    }
}
