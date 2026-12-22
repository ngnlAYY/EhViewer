//! The groups of the side sheet and the management of the labels.

use std::collections::BTreeMap;

use ehviewer_domain::label_rules::{self, DefaultChoice, NameCheck};

use super::{Dialog, DownloadsModel, Group, Notice, Rejection, Sheet};
use crate::env::{DefaultLabel, FilterMode};
use crate::navigator::Command;

impl DownloadsModel {
    pub(super) fn read_sheet(&self) -> Sheet {
        let custom = self.filter.mode == FilterMode::Custom;
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut ungrouped = 0;
        for item in &self.items {
            if custom {
                match &item.label {
                    Some(label) => *counts.entry(label.clone()).or_default() += 1,
                    None => ungrouped += 1,
                }
            } else if item.artists.is_empty() {
                ungrouped += 1;
            } else {
                let mut artists = item.artists.clone();
                artists.sort();
                artists.dedup();
                for artist in artists {
                    *counts.entry(artist).or_default() += 1;
                }
            }
        }
        let names: Vec<String> = if custom {
            self.downloads.labels()
        } else {
            counts.keys().cloned().collect()
        };
        Sheet {
            editable: custom,
            total: self.items.len(),
            all_selected: self.filter.label.as_deref() == Some(""),
            ungrouped,
            ungrouped_selected: self.filter.label.is_none(),
            groups: names
                .into_iter()
                .map(|name| Group {
                    shown: self.shown_name(&name),
                    count: counts.get(&name).copied().unwrap_or(0),
                    selected: self.filter.label.as_deref() == Some(name.as_str()),
                    name,
                })
                .collect(),
        }
    }

    /// Shows a group and remembers it: the empty text shows every download
    /// and `None` the downloads without a group.
    pub(super) fn show_group(&mut self, label: Option<&str>) {
        self.downloads.set_recent_label(label);
        self.options = self.downloads.options();
        self.filter.label = label.map(str::to_owned);
        self.fab.hidden = false;
        self.reload();
        self.base.bump();
    }

    /// A group of the side sheet was tapped; the sheet closes.
    pub fn select_group(&mut self, label: Option<&str>) {
        self.show_group(label);
        self.base.command(Command::CloseSideSheet);
    }

    /// Opens the menu of what the list groups by.
    pub fn choose_grouping(&mut self) {
        self.dialog = Some(Dialog::Grouping {
            selected: self.filter.mode,
        });
        self.base.bump();
    }

    /// A grouping was picked: the list shows every download grouped by it.
    pub fn grouping_picked(&mut self, mode: FilterMode) {
        if !matches!(self.dialog, Some(Dialog::Grouping { .. })) {
            return;
        }
        self.dialog = None;
        self.filter.mode = mode;
        self.downloads.set_grouping(mode);
        self.show_group(Some(""));
    }

    /// Opens the dialog that names a new label.
    pub fn new_label(&mut self) {
        self.dialog = Some(Dialog::LabelName {
            renaming: None,
            text: String::new(),
            rejection: None,
        });
        self.base.bump();
    }

    /// Opens the dialog that renames a label.
    pub fn rename_label(&mut self, label: &str) {
        self.dialog = Some(Dialog::LabelName {
            renaming: Some(label.to_owned()),
            text: label.to_owned(),
            rejection: None,
        });
        self.base.bump();
    }

    /// The name typed in the label dialog.
    pub fn label_text(&mut self, text: &str) {
        if let Some(Dialog::LabelName {
            text: typed,
            rejection,
            ..
        }) = &mut self.dialog
        {
            text.clone_into(typed);
            *rejection = None;
            self.base.bump();
        }
    }

    /// The label dialog was confirmed: the label is added or renamed unless
    /// the name is rejected, which the dialog then says.
    pub fn confirm_label(&mut self) {
        let Some(Dialog::LabelName { renaming, text, .. }) = self.dialog.clone() else {
            return;
        };
        let names: Vec<_> = self.downloads.labels().into_iter().map(Some).collect();
        let rejection =
            match label_rules::validate_name(&names, &text, text.trim().is_empty(), &self.reserved)
            {
                NameCheck::Valid => None,
                NameCheck::Blank => Some(Rejection::Blank),
                NameCheck::Reserved => Some(Rejection::Reserved),
                NameCheck::Duplicate => Some(Rejection::Duplicate),
            };
        if rejection.is_some() {
            self.dialog = Some(Dialog::LabelName {
                renaming,
                text,
                rejection,
            });
            self.base.bump();
            return;
        }
        self.dialog = None;
        let stored = match &renaming {
            None => self.downloads.add_label(&text),
            Some(from) => self.downloads.rename_label(from, &text),
        };
        match stored {
            Err(failure) => self.notice = Some(Notice::Failed(failure)),
            Ok(()) => {
                if renaming.is_some() && self.filter.label == renaming {
                    self.show_group(Some(&text));
                }
            }
        }
        self.reload();
        self.base.bump();
    }

    /// Asks to delete a label.
    pub fn delete_label(&mut self, label: &str) {
        self.dialog = Some(Dialog::DeleteLabel(label.to_owned()));
        self.base.bump();
    }

    /// The deletion was confirmed: the label goes and its downloads return to
    /// the default group.
    pub fn confirm_delete_label(&mut self) {
        let Some(Dialog::DeleteLabel(label)) = self.dialog.take() else {
            return;
        };
        if let Err(failure) = self.downloads.delete_label(&label) {
            self.notice = Some(Notice::Failed(failure));
        } else if self.filter.label.as_deref() == Some(label.as_str()) {
            self.show_group(Some(""));
        }
        self.reload();
        self.base.bump();
    }

    /// A label was dragged from position `from` to position `to`.
    pub fn move_label(&mut self, from: usize, to: usize) {
        if let Err(failure) = self.downloads.move_label(from, to) {
            self.notice = Some(Notice::Failed(failure));
        }
        self.rebuild_sheet();
        self.base.bump();
    }

    /// Opens the menu of the label new downloads use.
    pub fn choose_default_label(&mut self) {
        let labels = self.downloads.labels();
        let names: Vec<_> = labels.iter().cloned().map(Some).collect();
        let (name, has_default) = match self.downloads.options().default_label {
            DefaultLabel::Ask => (None, false),
            DefaultLabel::Ungrouped => (None, true),
            DefaultLabel::Label(label) => (Some(label), true),
        };
        self.dialog = Some(Dialog::DefaultLabel {
            selected: label_rules::default_selection(&names, name.as_deref(), has_default),
            labels,
        });
        self.base.bump();
    }

    /// A choice of the default label menu: 0 asks, 1 is the default group and
    /// `n` the label at position `n - 2`.
    pub fn default_label_picked(&mut self, entry: usize) {
        let Some(Dialog::DefaultLabel { labels, .. }) = &self.dialog else {
            return;
        };
        let Ok(entry) = i32::try_from(entry) else {
            return;
        };
        let Ok(choice) = label_rules::default_choice(entry, labels.len()) else {
            return;
        };
        match choice {
            DefaultChoice::Ask => self.downloads.set_default_label(DefaultLabel::Ask),
            DefaultChoice::Default => self.downloads.set_default_label(DefaultLabel::Ungrouped),
            DefaultChoice::Label(slot) => self
                .downloads
                .set_default_label(DefaultLabel::Label(labels[slot].clone())),
        }
        self.dialog = None;
        self.options = self.downloads.options();
        self.base.bump();
    }
}
