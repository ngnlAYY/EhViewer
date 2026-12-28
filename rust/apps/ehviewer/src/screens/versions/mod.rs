//! The versions' side of the host over the services.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::clock::{Clock, format_posted};
use ehviewer_data::settings::TypedRead;
use ehviewer_data::versions::{CheckRun, Versions as Store};
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::download::DownloadState;
use ehviewer_domain::gallery_versions::{Depth, Reuse, VersionKey};
use ehviewer_domain::session::Failure as SiteFailure;
use ehviewer_domain::settings::catalog;
use ehviewer_download::Library;
use ehviewer_download::update::CompareError;
use ehviewer_engine::Error as SiteError;
use ehviewer_i18n::Str;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::{
    Borrowed, CheckFeed, CheckScope, CheckStep, Failure, Inherited, JudgeError, Versions, Work,
};
use ehviewer_spider::page_tokens::is_page_token;
use ehviewer_storage::lists::DownloadLabel;
use tokio::runtime::Handle;

use super::blocking::{blocking, offload};
use super::failure::{failure, logged};
use super::settings_read;
use crate::services::{Judgements, Replacements, VisitLog};

mod newest;

/// The age of the last complete automatic check at which another is due.
const CHECK_EVERY_MILLIS: i64 = 24 * 60 * 60 * 1000;

pub(super) struct Known {
    pub data: Arc<Data>,
    pub store: Store,
    pub library: Arc<Library>,
    pub replacements: Arc<Replacements>,
    pub judgements: Arc<Judgements>,
    pub clock: Arc<dyn Clock>,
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

/// The screens' form of `error`, which tells what only this judgement meets
/// from what every further one would.
fn judge_error(error: CompareError) -> JudgeError {
    match error {
        CompareError::Incomplete => JudgeError::Gallery(Failure::keyed(Str::UpdateCheckIncomplete)),
        CompareError::Interrupted
        | CompareError::Site(
            SiteError::Failure(SiteFailure::GalleryUnavailable(_))
            | SiteError::HttpStatus(404 | 410),
        ) => JudgeError::Gallery(failure(error)),
        CompareError::Site(_) => JudgeError::Site(failure(error)),
    }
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
    fn newer(&self, galleries: &[i64]) -> HashMap<i64, VersionKey> {
        self.store.newer(galleries)
    }

    fn earlier_downloads(&self, gallery_id: i64) -> Vec<i64> {
        self.judgements.earlier_downloads(gallery_id)
    }

    fn newest_summary(&self, newer: VersionKey) -> Work<Result<GalleryItemSummary, Failure>> {
        let data = Arc::clone(&self.data);
        let store = self.store.clone();
        let clock = Arc::clone(&self.clock);
        Box::pin(async move {
            let posted = |seconds| format_posted(clock.as_ref(), seconds);
            newest::summary(&data, &store, &posted, newer).await
        })
    }

    fn judge(
        &self,
        newer: VersionKey,
        pages: Option<usize>,
        mut known: BTreeMap<i32, String>,
        depth: Depth,
    ) -> Work<Result<Reuse, JudgeError>> {
        // Previews that link by hash carry no page token.
        known.retain(|_, token| is_page_token(token));
        let judgements = Arc::clone(&self.judgements);
        Box::pin(async move {
            judgements
                .judge(&newer, pages, &known, depth)
                .await
                .map_err(judge_error)
        })
    }

    fn delete_earlier_answer(&self) -> bool {
        self.store.delete_earlier_answer()
    }

    fn set_delete_earlier_answer(&self, delete: bool) {
        self.store.set_delete_earlier_answer(delete);
    }

    fn automatic_check_due(&self) -> bool {
        let now = self.clock.now_millis();
        self.store.last_automatic_check().is_none_or(|last| {
            // A clock that was set back says nothing about the age.
            now < last || now - last >= CHECK_EVERY_MILLIS
        })
    }

    fn automatic_check_done(&self) {
        self.store.set_last_automatic_check(self.clock.now_millis());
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
        Box::pin(async move { answer.await.map_err(failure).and_then(|applied| applied) })
    }
}

#[cfg(test)]
mod tests;
