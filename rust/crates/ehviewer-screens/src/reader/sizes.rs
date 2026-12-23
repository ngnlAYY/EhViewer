//! The size each page takes on the screen while it has no image.

use std::collections::BTreeSet;

use ehviewer_reader::page::Page;
use ehviewer_reader::picture::Size;

/// The stand-ins behind
/// [`ReaderModel::page_size`](super::ReaderModel::page_size). The pages of a
/// gallery mostly share their proportions, so a page keeps its place when its
/// first image comes.
///
/// A new size is taken in time proportional to the pages it lends it to, so a
/// page whose size stays costs nothing.
pub(super) struct Sizes {
    decoded: Vec<Option<Size>>,
    known: BTreeSet<usize>,
    stand_ins: Vec<Option<Size>>,
}

impl Sizes {
    pub(super) fn new(pages: &[Page]) -> Self {
        Self::of(pages.iter().map(Page::size).collect())
    }

    pub(super) fn of(decoded: Vec<Option<Size>>) -> Self {
        let mut sizes = Self {
            known: (0..decoded.len())
                .filter(|&index| decoded[index].is_some())
                .collect(),
            stand_ins: vec![None; decoded.len()],
            decoded,
        };
        for index in 0..sizes.stand_ins.len() {
            sizes.stand_ins[index] = sizes.nearest(index);
        }
        sizes
    }

    pub(super) fn get(&self, index: usize) -> Option<Size> {
        self.stand_ins.get(index).copied().flatten()
    }

    /// Page `index` now has the decoded size `size`: tells `changed` every page
    /// whose stand-in that changes.
    pub(super) fn update(
        &mut self,
        index: usize,
        size: Option<Size>,
        mut changed: impl FnMut(usize),
    ) {
        if size.is_none() || self.decoded.get(index).is_none_or(|held| *held == size) {
            return;
        }
        self.decoded[index] = size;
        self.known.insert(index);
        // Only the pages between the decoded neighbours can borrow from `index`.
        let start = self
            .known
            .range(..index)
            .next_back()
            .map_or(0, |&before| before + 1);
        let end = self
            .known
            .range(index + 1..)
            .next()
            .map_or(self.decoded.len(), |&after| after);
        for page in start..end {
            let size = self.nearest(page);
            if std::mem::replace(&mut self.stand_ins[page], size) != size {
                changed(page);
            }
        }
    }

    fn nearest(&self, index: usize) -> Option<Size> {
        let before = self.known.range(..=index).next_back().copied();
        let after = self.known.range(index..).next().copied();
        let from = match (before, after) {
            (Some(before), Some(after)) if after - index < index - before => Some(after),
            (before, after) => before.or(after),
        };
        from.and_then(|from| self.decoded[from])
    }
}
