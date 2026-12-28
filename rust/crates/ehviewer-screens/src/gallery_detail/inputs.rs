//! The inputs of the toolbar and the dialogs.

use std::sync::Arc;

use ehviewer_screen_rules::gallery_detail::{Action, Viewer};

use super::{Dialog, GalleryDetailModel, Shown};

impl GalleryDetailModel {
    /// The share button.
    pub fn share(&mut self) {
        self.act(Action::SharePicked);
    }

    /// The add tag button.
    pub fn add_tag(&mut self) {
        let viewer = match &self.shown {
            Shown::Detail(page) => Viewer::Loaded {
                guest: page.detail.api_uid < 0,
            },
            _ => Viewer::Pending,
        };
        self.act(Action::AddTagPicked(viewer));
    }

    /// The tags the add tag dialog gave; none votes nothing.
    pub fn tags_chosen(&mut self, tags: &[String]) {
        if self.dialog == Some(Dialog::AddTags) {
            self.dialog = None;
            self.voting = tags.join(",");
            self.act(Action::TagsChosen {
                empty: tags.is_empty(),
            });
        }
    }

    /// Votes `tag` of the loaded page: `1` up, `-1` down, `0` withdraws.
    pub fn vote_tag(&mut self, tag: &str, vote: i32) {
        if let Shown::Detail(page) = &self.shown {
            self.start_vote(Arc::clone(page), tag.to_owned(), vote);
            self.base.bump();
        }
    }

    /// The refresh button.
    pub fn refresh(&mut self) {
        self.act(Action::RefreshPicked);
    }

    /// The clear image cache button.
    pub fn clear_cache(&mut self) {
        self.act(Action::ClearCachePicked {
            loaded: matches!(self.shown, Shown::Detail(_)),
        });
    }

    /// The open with other app button.
    pub fn open_browser(&mut self) {
        self.act(Action::BrowserPicked);
    }

    /// The export as archive button.
    pub fn export(&mut self) {
        let finished = self
            .details
            .download(self.gallery_id)
            .is_some_and(|download| {
                download.state == ehviewer_domain::download::DownloadState::Finished
            });
        self.act(Action::ExportPicked { finished });
    }

    /// The error was tapped.
    pub fn retry(&mut self) {
        self.act(Action::RetryTapped);
    }

    /// The confirm button of the shown dialog.
    pub fn confirm(&mut self) {
        match self.dialog.take() {
            Some(Dialog::ConfirmClearCache) => self.act(Action::ClearConfirmed),
            Some(Dialog::FilterUploader { .. }) => self.filter_confirmed(),
            Some(Dialog::FilterTag { tag }) => self.filter_tag_confirmed(&tag),
            Some(dialog) => self.dialog = Some(dialog),
            None => {}
        }
    }

    /// The offer to read from the linked page was answered.
    pub fn read_from_answered(&mut self, read: bool) {
        if matches!(self.dialog, Some(Dialog::ReadFrom { .. })) {
            self.dialog = None;
            self.act(Action::ReadFromAnswered { read });
        }
    }

    /// The shown dialog was dismissed.
    pub fn dismiss_dialog(&mut self) {
        self.dialog = None;
        self.base.bump();
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.base.bump();
    }
}
