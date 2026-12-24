//! The versions' side of the host over the services.

use std::collections::HashSet;
use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::settings::TypedRead;
use ehviewer_data::versions::{CheckRun, Versions as Store};
use ehviewer_domain::download::DownloadState;
use ehviewer_domain::gallery_versions::VersionKey;
use ehviewer_domain::settings::catalog;
use ehviewer_download::Library;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::{
    Borrowed, CheckFeed, CheckScope, CheckStep, Failure, Inherited, Versions, Work,
};
use ehviewer_storage::lists::DownloadLabel;
use tokio::runtime::Handle;

use super::blocking::{blocking, offload};
use super::failure::{failure, logged};
use super::settings_read;
use crate::services::{Replacements, VisitLog};

pub(super) struct Known {
    pub data: Arc<Data>,
    pub store: Store,
    pub library: Arc<Library>,
    pub replacements: Arc<Replacements>,
    pub settings: SharedPreferences,
    pub visits: VisitLog,
    pub handle: Handle,
}

/// What a check still has to do.
enum Stage {
    /// The galleries are to be read.
    Start(CheckScope),
    Asking {
        run: CheckRun,
        /// The galleries of the run, in the order it asks about them.
        galleries: Vec<i64>,
    },
    Over,
}

struct Check {
    data: Arc<Data>,
    store: Store,
    visits: VisitLog,
    stage: Stage,
}

/// The galleries of `scope`, each once and none without a token, which is what
/// a [`CheckRun`] asks about.
fn galleries(
    data: &Data,
    visits: &VisitLog,
    scope: CheckScope,
) -> Result<Vec<VersionKey>, Failure> {
    let mut galleries = match scope {
        CheckScope::Galleries(galleries) => galleries
            .into_iter()
            .map(|(gallery_id, token)| VersionKey { gallery_id, token })
            .collect(),
        CheckScope::History => {
            visits.wait();
            data.history_versions().map_err(failure)?
        }
        CheckScope::LocalFavorites => data.local_favorite_versions().map_err(failure)?,
    };
    let mut seen = HashSet::new();
    galleries.retain(|gallery| !gallery.token.is_empty() && seen.insert(gallery.gallery_id));
    Ok(galleries)
}

/// Whether `label` can be given to another download: the default group, or a
/// label that is among `labels`.
fn usable(label: Option<&str>, labels: impl FnOnce() -> Vec<DownloadLabel>) -> bool {
    label.is_none_or(|label| labels().iter().any(|known| known.label == label))
}

impl Check {
    async fn step(&mut self) -> Option<Result<CheckStep, Failure>> {
        // The stage changes only once the galleries are there, so a step that
        // is dropped before leaves the check as it was.
        if let Stage::Start(scope) = &self.stage {
            let scope = scope.clone();
            let data = Arc::clone(&self.data);
            let visits = self.visits.clone();
            let read = offload(move || {
                let site = data.settings().gallery_site_or_default();
                Ok((site, galleries(&data, &visits, scope)?))
            })
            .await;
            match read {
                Ok((site, keys)) => {
                    let galleries: Vec<i64> = keys.iter().map(|key| key.gallery_id).collect();
                    let total = galleries.len();
                    let run = self.store.check(self.data.engine().clone(), site, keys);
                    self.stage = Stage::Asking { run, galleries };
                    // The size of the check shows before the first request,
                    // which may wait for the other checks.
                    if total > 0 {
                        return Some(Ok(CheckStep {
                            done: 0,
                            total,
                            refused: 0,
                            newer: 0,
                        }));
                    }
                }
                Err(error) => {
                    self.stage = Stage::Over;
                    return Some(Err(error));
                }
            }
        }
        let Stage::Asking { run, galleries } = &mut self.stage else {
            return None;
        };
        Some(match run.step().await? {
            Ok(step) => Ok(CheckStep {
                done: step.done,
                total: step.total,
                refused: step.refused,
                // What the store knows of a refused gallery is from before
                // this check, which did not see it.
                newer: self
                    .store
                    .newer(&galleries[..step.done])
                    .keys()
                    .filter(|gallery| !run.refused().contains(gallery))
                    .count(),
            }),
            Err(error) => Err(failure(error)),
        })
    }
}

impl CheckFeed for Check {
    fn next(&mut self) -> Borrowed<'_, Option<Result<CheckStep, Failure>>> {
        Box::pin(self.step())
    }
}

impl Versions for Known {
    fn newer(&self, galleries: &[i64]) -> HashSet<i64> {
        self.store.newer(galleries).into_keys().collect()
    }

    fn check(&self, scope: CheckScope) -> Box<dyn CheckFeed> {
        Box::new(Check {
            data: Arc::clone(&self.data),
            store: self.store.clone(),
            visits: self.visits.clone(),
            stage: Stage::Start(scope),
        })
    }

    fn follow(&self, earlier: i64, newer: i64) {
        self.store.follow(earlier, newer);
    }

    fn adopt(&self, newer: i64) -> Work<()> {
        let data = Arc::clone(&self.data);
        let store = self.store.clone();
        let visits = self.visits.clone();
        blocking(move || {
            let ancestors = store.ancestors(newer);
            if ancestors.is_empty() {
                return;
            }
            // The position needs the gallery's row, which the visit stores.
            visits.wait();
            let Some(gallery) =
                logged("adopted gallery", data.stored_summary(newer)).and_then(|stored| stored)
            else {
                return;
            };
            let pages = logged("earlier reading progress", data.read_pages(&ancestors));
            let Some(mut page) = pages.and_then(|pages| {
                ancestors
                    .iter()
                    .find_map(|earlier| pages.get(earlier).copied())
            }) else {
                return;
            };
            if gallery.page_count > 0 {
                page = page.min(gallery.page_count - 1);
            }
            logged("adopted position", data.adopt_read_page(newer, page));
        })
    }

    fn inherited(&self, newer: i64) -> Inherited {
        let japanese = settings_read::read(&self.settings, |preferences| {
            preferences.flag(catalog::SHOW_JPN_TITLE)
        });
        let found = self.store.ancestors(newer).into_iter().find_map(|earlier| {
            self.library
                .with_item(earlier, |item| {
                    (item.state != DownloadState::Invalid).then(|| {
                        let title = item.title(japanese).to_owned();
                        (item.label.clone(), (earlier, title))
                    })
                })
                .flatten()
        });
        let Some((label, earlier)) = found else {
            return Inherited::default();
        };
        Inherited {
            label: usable(label.as_deref(), || self.library.labels()).then_some(label),
            earlier: Some(earlier),
        }
    }

    fn answer_replacement(
        &self,
        earlier: i64,
        newer: i64,
        delete: bool,
    ) -> Work<Result<(), Failure>> {
        let replacements = Arc::clone(&self.replacements);
        // A task of its own: a deletion must not stop half way when the screen
        // that asked goes.
        let answer = self.handle.spawn(async move {
            replacements
                .answer(earlier, newer, delete)
                .await
                .map_err(failure)
        });
        Box::pin(async move { answer.await.unwrap_or_else(|error| Err(failure(error))) })
    }
}

#[cfg(test)]
mod tests;
