//! The revision a renderer follows, and which rows of a list changed.

use std::sync::Arc;

use tokio::sync::watch;

/// A counter that increases whenever view data changes. Clones share it.
///
/// A renderer reads [`revision`](Self::revision) each frame, or waits on a
/// [`subscribe`](Self::subscribe)d receiver, and rebuilds when it moved.
#[derive(Clone, Debug)]
pub struct Changes {
    sender: Arc<watch::Sender<u64>>,
    parent: Option<Box<Changes>>,
}

impl Changes {
    /// A counter at revision 0.
    #[must_use]
    pub fn new() -> Self {
        Self {
            sender: Arc::new(watch::Sender::new(0)),
            parent: None,
        }
    }

    /// A counter at revision 0 for one screen, whose bumps also bump this one:
    /// this revision follows every screen, each child's tells which changed.
    #[must_use]
    pub fn child(&self) -> Self {
        Self {
            sender: Arc::new(watch::Sender::new(0)),
            parent: Some(Box::new(self.clone())),
        }
    }

    /// Records a change.
    pub fn bump(&self) {
        self.sender.send_modify(|revision| *revision += 1);
        if let Some(parent) = &self.parent {
            parent.bump();
        }
    }

    /// The current revision.
    #[must_use]
    pub fn revision(&self) -> u64 {
        *self.sender.borrow()
    }

    /// A receiver that wakes when the revision moves.
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.sender.subscribe()
    }
}

impl Default for Changes {
    fn default() -> Self {
        Self::new()
    }
}

/// Which rows of a list changed since a reader last read it.
///
/// The list's owner marks every change of anything a row shows; a reader keeps
/// the [`revision`](Self::revision) of the rows it has and asks
/// [`since`](Self::since) for the ones to read again.
#[derive(Clone, Debug, Default)]
pub struct RowChanges {
    /// How many marks were made.
    revision: u64,
    /// The revision at which the whole list last changed.
    whole: u64,
    /// The revision at which each row last changed.
    stamps: Vec<u64>,
}

/// What a reader has to read again.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Since {
    /// Nothing: its rows stand.
    Same,
    /// The rows at these indices, ascending; appended rows included.
    Rows(Vec<usize>),
    /// The whole list.
    All,
}

impl RowChanges {
    /// The rows are another list, reordered or shrunk; it has `len` rows.
    pub fn replaced(&mut self, len: usize) {
        self.revision += 1;
        self.whole = self.revision();
        self.stamps.clear();
        self.stamps.resize(len, self.whole);
    }

    /// Rows were appended, up to `len` rows in all.
    pub fn grown(&mut self, len: usize) {
        if len < self.stamps.len() {
            self.replaced(len);
            return;
        }
        self.revision += 1;
        self.stamps.resize(len, self.revision());
    }

    /// The row at `index` changed.
    pub fn changed(&mut self, index: usize) {
        self.revision += 1;
        let now = self.revision();
        match self.stamps.get_mut(index) {
            Some(stamp) => *stamp = now,
            None => self.whole = now,
        }
    }

    /// Every row may read differently, as after a display setting changed.
    pub fn changed_all(&mut self) {
        self.replaced(self.stamps.len());
    }

    /// Something a reader holds beside the rows changed: the revision moves
    /// without a row, so that it tells whether the reader has the change.
    pub fn touched(&mut self) {
        self.revision += 1;
    }

    /// The revision of the rows: it starts at 1, so that a reader holding 0
    /// reads everything, and moves with every mark.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision + 1
    }

    /// What a reader of the rows at revision `held` has to read again.
    #[must_use]
    pub fn since(&self, held: u64) -> Since {
        if held == 0 || held > self.revision() || held < self.whole {
            return Since::All;
        }
        let rows: Vec<usize> = self
            .stamps
            .iter()
            .enumerate()
            .filter(|(_, stamp)| **stamp > held)
            .map(|(index, _)| index)
            .collect();
        if rows.is_empty() {
            Since::Same
        } else {
            Since::Rows(rows)
        }
    }
}

#[cfg(test)]
mod tests;
