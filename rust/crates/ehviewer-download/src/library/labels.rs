//! The download labels and the assignment of downloads to them.

use ehviewer_domain::label_rules::{self, Label};
use ehviewer_domain::list_order::{delete_positions, finish_drag};
use ehviewer_storage::downloads;
use ehviewer_storage::lists::{self, DownloadLabel};

use super::Library;
use crate::error::Error;

fn names(labels: &[DownloadLabel]) -> Vec<Label> {
    labels
        .iter()
        .map(|label| Some(label.label.clone()))
        .collect()
}

fn slot(value: usize) -> Result<i32, Error> {
    i32::try_from(value).map_err(|_| Error::InvalidInput)
}

impl Library {
    /// Every label, in position order.
    #[must_use]
    pub fn labels(&self) -> Vec<DownloadLabel> {
        self.lists().labels.clone()
    }

    /// Whether a label of that name exists; the default group (`None`) never
    /// does.
    #[must_use]
    pub fn contains_label(&self, label: Option<&str>) -> bool {
        label_rules::lookup(&names(&self.lists().labels), label).is_some()
    }

    /// Adds a label at the end. Returns it with its new id, or `None` for the
    /// default group or a name that exists.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn add_label(&self, label: Option<&str>) -> Result<Option<DownloadLabel>, Error> {
        let mut lists = self.lists();
        let Some(position) = label_rules::add(&names(&lists.labels), label) else {
            return Ok(None);
        };
        let Some(name) = label else {
            return Ok(None);
        };
        let stored = self.write(|database| {
            lists::add_download_label(
                database,
                &DownloadLabel {
                    label: name.to_owned(),
                    position: slot(position)
                        .map_err(|_| ehviewer_storage::query::Error::Constraint)?,
                    id: None,
                },
            )
        })?;
        lists.labels.push(stored.clone());
        Ok(Some(stored))
    }

    /// Renames a label; the downloads that carry it follow. A name that is not
    /// a label changes nothing.
    ///
    /// # Errors
    /// The error of the database write, for example a name another label
    /// has.
    pub fn rename_label(&self, from: &str, to: &str) -> Result<(), Error> {
        let mut lists = self.lists();
        let Some(index) = label_rules::lookup(&names(&lists.labels), Some(from)) else {
            return Ok(());
        };
        let renamed = DownloadLabel {
            label: to.to_owned(),
            ..lists.labels[index].clone()
        };
        self.write(|database| {
            lists::update_download_labels(database, std::slice::from_ref(&renamed))
        })?;
        lists.labels[index] = renamed;
        let carriers: Vec<Label> = lists.items.iter().map(|item| item.label.clone()).collect();
        for at in label_rules::matching(&carriers, Some(from)) {
            lists.items[at].label = Some(to.to_owned());
        }
        Ok(())
    }

    /// Deletes a label; the labels after it move up and its downloads fall
    /// back to the default group.
    ///
    /// # Errors
    /// [`Error::UnknownLabel`] for a name that is not a label, and the error of
    /// the database write.
    pub fn delete_label(&self, label: &str) -> Result<(), Error> {
        let mut lists = self.lists();
        let index = label_rules::lookup(&names(&lists.labels), Some(label))
            .ok_or_else(|| Error::UnknownLabel(label.to_owned()))?;
        let positions: Vec<i32> = lists.labels.iter().map(|label| label.position).collect();
        let plan = delete_positions(&positions, slot(index)?)?;
        let removed = lists.labels[index].clone();
        self.write(|database| lists::remove_download_label(database, &removed))?;
        for (at, position) in plan.indices.iter().zip(&plan.positions) {
            let at = usize::try_from(*at).map_err(|_| Error::InvalidInput)?;
            lists.labels[at].position = *position;
        }
        lists.labels.remove(index);
        let carriers: Vec<Label> = lists.items.iter().map(|item| item.label.clone()).collect();
        for at in label_rules::matching(&carriers, Some(label)) {
            lists.items[at].label = None;
        }
        Ok(())
    }

    /// Moves the label in slot `from` to slot `to` and stores the positions of
    /// the labels in between.
    ///
    /// # Errors
    /// [`Error::InvalidInput`] for a slot outside the labels, and the error of
    /// the database write.
    pub fn move_label(&self, from: usize, to: usize) -> Result<(), Error> {
        let mut lists = self.lists();
        let count = lists.labels.len();
        if from >= count || to >= count {
            return Err(Error::InvalidInput);
        }
        let reindex = finish_drag(slot(count)?, slot(from)?, slot(to)?)?;
        let mut moved = lists.labels.clone();
        let label = moved.remove(from);
        moved.insert(to, label);
        let mut changed = Vec::new();
        for at in reindex.indices {
            let at = usize::try_from(at).map_err(|_| Error::InvalidInput)?;
            moved[at].position = slot(at)?;
            changed.push(moved[at].clone());
        }
        self.write(|database| lists::update_download_labels(database, &changed))?;
        lists.labels = moved;
        Ok(())
    }

    /// Moves the downloads of `gallery_ids` to `label` (`None` is the default
    /// group). Returns `false` and changes nothing for a label that does not
    /// exist.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn change_label(&self, gallery_ids: &[i64], label: Option<&str>) -> Result<bool, Error> {
        let mut lists = self.lists();
        if !label_rules::can_assign(&names(&lists.labels), label) {
            return Ok(false);
        }
        let mut rows = Vec::new();
        let mut changed = Vec::new();
        for item in lists
            .items
            .iter()
            .filter(|item| gallery_ids.contains(&item.gid()))
        {
            let mut moved = item.clone();
            moved.label = label.map(str::to_owned);
            rows.push(moved.to_row().download);
            changed.push(moved);
        }
        self.write(|database| downloads::update_downloads(database, &rows))?;
        for moved in &changed {
            if let Some(item) = lists
                .items
                .iter_mut()
                .find(|item| item.gid() == moved.gid())
            {
                item.label.clone_from(&moved.label);
            }
        }
        Ok(true)
    }
}
