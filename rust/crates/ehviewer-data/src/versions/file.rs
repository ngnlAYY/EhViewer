//! The content of the version file: its merge rules, its bounds and its
//! encoding. Every list is in the order of its last change, oldest first.

use std::collections::{HashMap, HashSet};

use ehviewer_domain::gallery_versions::{VersionFact, VersionKey};
use ehviewer_preferences::preferences::Value;
use serde::{Deserialize, Serialize};

use crate::error::Error;

pub(super) const MAX_RECORDS: usize = 4096;
/// The most links that no wish names.
pub(super) const MAX_LINKS: usize = 512;
pub(super) const MAX_WISHES: usize = 512;
/// The site's tokens are ten characters.
pub(super) const MAX_TOKEN: usize = 32;
pub(super) const MAX_ANCESTORS: usize = 16;

#[derive(Debug, Default, Deserialize, PartialEq, Serialize)]
pub(super) struct State {
    /// `(gallery, newest version, its token)`, one per gallery.
    pub(super) records: Vec<(i64, i64, String)>,
    /// `(newer, earlier)`, unique.
    pub(super) links: Vec<(i64, i64)>,
    /// `(earlier, newer, added)`, one per earlier gallery; `added` is the
    /// time the download of `earlier` the wish is about was added.
    pub(super) wishes: Vec<(i64, i64, i64)>,
    /// The last answer about deleting an earlier version.
    #[serde(default)]
    pub(super) delete_earlier: bool,
    /// When the last complete automatic check ended, in epoch milliseconds.
    #[serde(default)]
    pub(super) checked: Option<i64>,
}

fn usable(gallery: i64, newest: i64, token: &str) -> bool {
    gallery != newest && !token.is_empty() && token.len() <= MAX_TOKEN
}

impl State {
    /// The content of a stored value; nothing when there is none or it does
    /// not decode. Entries that break a rule are dropped.
    pub(super) fn decode(value: Option<&Value>) -> Self {
        let Some(value) = value else {
            return Self::default();
        };
        let decoded = match value {
            Value::Bytes(bytes) => {
                let mut rest = bytes.as_slice();
                ciborium::from_reader::<Self, _>(&mut rest)
                    .ok()
                    .filter(|_| rest.is_empty())
            }
            _ => None,
        };
        let Some(mut state) = decoded else {
            log::error!("gallery versions: the stored value does not decode");
            return Self::default();
        };
        state
            .records
            .retain(|(gallery, newest, token)| usable(*gallery, *newest, token));
        state.wishes.retain(|(earlier, newer, _)| earlier != newer);
        state.wishes.truncate(MAX_WISHES);
        state.bound();
        state
    }

    pub(super) fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        ciborium::into_writer(self, &mut bytes).expect("lists of integers and texts serialize");
        bytes
    }

    fn record(&self, gallery: i64) -> Option<&(i64, i64, String)> {
        self.records.iter().find(|record| record.0 == gallery)
    }

    pub(super) fn learn(&mut self, fact: &VersionFact) {
        match fact {
            VersionFact::Latest { gallery_id } => {
                self.records.retain(|record| record.0 != *gallery_id);
            }
            VersionFact::Replaced { gallery_id, newest } => {
                self.replace(*gallery_id, newest.gallery_id, &newest.token);
            }
            // A page may lag behind the API, so it only raises: to the version
            // it lists, or to the one already known to replace that.
            VersionFact::Listed { gallery_id, newest } => {
                let (target, token) = self
                    .record(newest.gallery_id)
                    .filter(|record| record.1 > newest.gallery_id)
                    .map_or_else(
                        || (newest.gallery_id, newest.token.clone()),
                        |record| (record.1, record.2.clone()),
                    );
                if self
                    .record(*gallery_id)
                    .is_none_or(|record| record.1 < target)
                {
                    self.replace(*gallery_id, target, &token);
                }
            }
        }
    }

    /// `newest` replaces `gallery`, and so everything `gallery` replaced.
    fn replace(&mut self, gallery: i64, newest: i64, token: &str) {
        if !usable(gallery, newest, token) {
            return;
        }
        // What moves on with its target has changed, so it goes to the end.
        let moved: Vec<_> = self
            .records
            .extract_if(.., |record| record.1 == gallery)
            .collect();
        self.records.extend(
            moved
                .into_iter()
                .filter(|record| record.0 != newest)
                .map(|record| (record.0, newest, token.to_owned())),
        );
        // An answer that says what is known leaves the record its age.
        if self
            .record(gallery)
            .is_none_or(|record| record.1 != newest || record.2 != token)
        {
            self.records.retain(|record| record.0 != gallery);
            self.records.push((gallery, newest, token.to_owned()));
        }
    }

    pub(super) fn newer(&self, asked: &HashSet<i64>) -> HashMap<i64, VersionKey> {
        self.records
            .iter()
            .filter(|record| asked.contains(&record.0))
            .map(|(gallery, newest, token)| {
                let key = VersionKey {
                    gallery_id: *newest,
                    token: token.clone(),
                };
                (*gallery, key)
            })
            .collect()
    }

    pub(super) fn follow(&mut self, earlier: i64, newer: i64) {
        if earlier == newer {
            return;
        }
        self.links.retain(|link| *link != (newer, earlier));
        self.links.push((newer, earlier));
    }

    /// Breadth first over the links and the records, each gallery once; then
    /// the nearest of them all, by identifier.
    pub(super) fn ancestors(&self, newer: i64) -> Vec<i64> {
        let mut found = vec![newer];
        let mut next = 0;
        while let Some(&gallery) = found.get(next) {
            for &(successor, earlier) in &self.links {
                if successor == gallery && !found.contains(&earlier) {
                    found.push(earlier);
                }
            }
            for record in &self.records {
                if record.1 == gallery && !found.contains(&record.0) {
                    found.push(record.0);
                }
            }
            next += 1;
        }
        found.remove(0);
        // A later gallery has a higher id, so it is the nearer version.
        found.sort_unstable_by(|a, b| b.cmp(a));
        found.truncate(MAX_ANCESTORS);
        found
    }

    pub(super) fn wishes(&self) -> &[(i64, i64, i64)] {
        &self.wishes
    }

    /// Sets the wish about `earlier` and returns the `(newer, added)` of the
    /// replaced wish. A wish that is not allowed changes nothing.
    pub(super) fn wish(
        &mut self,
        earlier: i64,
        newer: i64,
        added: i64,
    ) -> Result<Option<(i64, i64)>, Error> {
        let previous = self
            .wishes
            .iter()
            .find(|wish| wish.0 == earlier)
            .map(|wish| (wish.1, wish.2));
        if earlier == newer || previous.is_none() && self.wishes.len() >= MAX_WISHES {
            return Err(Error::InvalidInput);
        }
        self.restore_wish(earlier, Some((newer, added)));
        Ok(previous)
    }

    /// Makes the wish about `earlier` hold `(newer, added)`, or be none.
    pub(super) fn restore_wish(&mut self, earlier: i64, wish: Option<(i64, i64)>) {
        self.wishes.retain(|stored| stored.0 != earlier);
        self.wishes
            .extend(wish.map(|(newer, added)| (earlier, newer, added)));
    }

    /// Evicts the oldest records, and the oldest links that no wish names,
    /// over their bounds.
    pub(super) fn bound(&mut self) {
        let excess = self.records.len().saturating_sub(MAX_RECORDS);
        self.records.drain(..excess);
        if self.links.len() <= MAX_LINKS {
            return;
        }
        let wishes: HashSet<(i64, i64)> = self.wishes.iter().map(|wish| (wish.0, wish.1)).collect();
        let named = |link: &(i64, i64)| wishes.contains(&(link.1, link.0));
        let unnamed = self.links.iter().filter(|link| !named(link)).count();
        let mut excess = unnamed.saturating_sub(MAX_LINKS);
        self.links.retain(|link| {
            let evicted = excess > 0 && !named(link);
            excess -= usize::from(evicted);
            !evicted
        });
    }
}
