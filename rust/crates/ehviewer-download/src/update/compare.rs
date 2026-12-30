//! The judgement of an update: which pages of a newer version the earlier
//! downloads hold, from what is stored and, for the tokens that are missing,
//! from the site, one document at a time.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ehviewer_domain::gallery_versions::{Comparison, Depth, FullReason, Reuse, VersionKey, reuse};
use ehviewer_spider::page_tokens::{Document, GalleryTokens};
use ehviewer_spider::{Directory, Registry, StoredPages, holds_page};
use tokio::task::spawn_blocking;

use super::StoredVersions;
use crate::library::Library;

/// One request's turn at a pace; the request is sent while it is held.
pub type Turn = Box<dyn Send>;

/// The pace of the requests a judgement sends.
pub trait Pace: Send + Sync {
    /// Waits until a request may be sent.
    fn turn(&self) -> Pin<Box<dyn Future<Output = Turn> + Send + '_>>;
}

/// The newer version a judgement is about.
#[derive(Clone, Copy, Debug)]
pub struct Newer<'a> {
    /// The gallery.
    pub key: &'a VersionKey,
    /// Its page count, when the caller knows it; a count stored or read from
    /// the site goes before it.
    pub pages: Option<usize>,
    /// Page tokens the caller has, such as those of the previews of the
    /// gallery's page, by page from zero.
    pub known: &'a BTreeMap<i32, String>,
}

/// Why there is no verdict.
#[derive(Debug)]
pub enum CompareError {
    /// A request to the site failed.
    Site(ehviewer_engine::Error),
    /// The site does not list the tokens of every page, and those it does list
    /// show no page in common.
    Incomplete,
    /// The stored pages were not read, because the runtime ends or a task
    /// failed.
    Interrupted,
}

impl fmt::Display for CompareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Site(error) => error.fmt(f),
            Self::Incomplete => f.write_str("the page tokens are incomplete"),
            Self::Interrupted => f.write_str("the comparison was interrupted"),
        }
    }
}

impl std::error::Error for CompareError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Site(error) => Some(error),
            Self::Incomplete | Self::Interrupted => None,
        }
    }
}

impl From<ehviewer_engine::Error> for CompareError {
    fn from(error: ehviewer_engine::Error) -> Self {
        Self::Site(error)
    }
}

/// Judges whether the download of `newer` can take pages from the listed
/// downloads of its earlier versions, which the source given to
/// [`Library::set_earlier_versions`] names. What is stored is used first; the
/// tokens that are missing are read from the site, each request taking a turn
/// of `pace`, and put into the info cache. With original images wanted, only
/// files that are the original count. Dropping the future sends nothing
/// further and ends the reading of files after the page at hand.
///
/// It runs inside a Tokio runtime.
///
/// # Errors
/// [`CompareError`].
pub async fn compare(
    library: &Arc<Library>,
    registry: &Arc<Registry>,
    newer: Newer<'_>,
    depth: Depth,
    pace: &dyn Pace,
) -> Result<Reuse, CompareError> {
    let original = registry.config().download_original;
    let (stored, mut tokens) = open(library, registry, newer).await?;
    if stored.is_empty() {
        // A viewer that cannot be read leaves the preview pages to ask.
        while tokens.pages().or(newer.pages).is_none()
            && let Some(document) = tokens.next(&[])
        {
            read(&mut tokens, document, pace).await?;
        }
        return Ok(Reuse::Full {
            pages: tokens
                .pages()
                .or(newer.pages)
                .ok_or(CompareError::Incomplete)?,
            reason: FullReason::NothingStored,
        });
    }
    let cancelled = Arc::new(AtomicBool::new(false));
    let _cancel = CancelOnDrop(Arc::clone(&cancelled));
    let mut state = State {
        stored,
        held: HashMap::new(),
    };
    // The earlier downloads whose tokens are read from the site.
    let mut earlier: HashMap<i64, GalleryTokens> = HashMap::new();
    // The newer version is read first while nothing is known of it, and the
    // two sides take turns afterwards.
    let mut earlier_turn = !tokens.tokens().is_empty();
    loop {
        let pages = tokens.pages().or(newer.pages);
        let untokened = state.stored.untokened();
        for download in &untokened {
            if let Entry::Vacant(vacant) = earlier.entry(download.gallery_id) {
                let key = VersionKey {
                    gallery_id: download.gallery_id,
                    token: download.token.clone(),
                };
                let directory = state.stored.directory(download.gallery_id);
                let reader = open_tokens(registry, key, directory, BTreeMap::new()).await?;
                state
                    .stored
                    .learn(download.gallery_id, &signed(reader.tokens()));
                vacant.insert(reader);
            }
        }
        let untokened = state.stored.untokened();
        let next_newer = {
            let wanted: Vec<usize> = (0..pages.unwrap_or(0)).collect();
            tokens.next(&wanted)
        };
        let next_earlier = untokened.iter().find_map(|download| {
            let document = earlier.get(&download.gallery_id)?.next(&download.pages)?;
            Some((download.gallery_id, document))
        });
        if let Some(pages) = pages {
            let read_all = next_newer.is_none() && next_earlier.is_none();
            let verdict;
            (state, verdict) = judge(
                state,
                Judged {
                    pages,
                    tokens: tokens.tokens(),
                    stored_known: untokened.is_empty(),
                    read_all,
                    depth,
                    original,
                },
                Arc::clone(&cancelled),
            )
            .await?;
            if let Some(verdict) = verdict {
                return Ok(verdict);
            }
        }
        let take_earlier = next_earlier.filter(|_| next_newer.is_none() || earlier_turn);
        if let Some((gallery_id, document)) = take_earlier {
            let Some(reader) = earlier.get_mut(&gallery_id) else {
                return Err(CompareError::Incomplete);
            };
            read(reader, document, pace).await?;
            state.stored.learn(gallery_id, &signed(reader.tokens()));
            earlier_turn = false;
        } else if let Some(document) = next_newer {
            read(&mut tokens, document, pace).await?;
            earlier_turn = true;
        } else {
            return Err(CompareError::Incomplete);
        }
    }
}

async fn read(
    tokens: &mut GalleryTokens,
    document: Document,
    pace: &dyn Pace,
) -> Result<(), CompareError> {
    let _turn = pace.turn().await;
    Ok(tokens.read(document).await?)
}

/// The stored pages of the earlier downloads and the token map of the newer
/// gallery, with the caller's tokens in it.
async fn open(
    library: &Arc<Library>,
    registry: &Arc<Registry>,
    newer: Newer<'_>,
) -> Result<(StoredVersions, GalleryTokens), CompareError> {
    let gallery_id = newer.key.gallery_id;
    let listed = Arc::clone(library);
    // The newer gallery may have a download of its own with a token map.
    let (stored, directory) = spawn_blocking(move || {
        let stored = listed
            .lineage(gallery_id)
            .map(|(versions, cache)| StoredVersions::open(&listed, &versions, cache.as_ref()));
        let directory = listed
            .item(gallery_id)
            .and_then(|item| listed.directory_of(&item).ok().flatten());
        (stored, directory)
    })
    .await
    .map_err(|_| CompareError::Interrupted)?;
    let stored = stored.unwrap_or_else(StoredVersions::none);
    let tokens = open_tokens(registry, newer.key.clone(), directory, newer.known.clone()).await?;
    Ok((stored, tokens))
}

async fn open_tokens(
    registry: &Arc<Registry>,
    key: VersionKey,
    directory: Option<Arc<dyn Directory>>,
    known: BTreeMap<i32, String>,
) -> Result<GalleryTokens, CompareError> {
    let registry = Arc::clone(registry);
    spawn_blocking(move || {
        let mut tokens = registry.gallery_tokens(key.gallery_id, &key.token, directory.as_deref());
        if !known.is_empty() {
            tokens.add(&known);
            tokens.save();
        }
        tokens
    })
    .await
    .map_err(|_| CompareError::Interrupted)
}

fn signed(tokens: BTreeMap<usize, String>) -> BTreeMap<i32, String> {
    tokens
        .into_iter()
        .filter_map(|(page, token)| Some((i32::try_from(page).ok()?, token)))
        .collect()
}

/// The stored pages and what was found out about their tokens.
struct State {
    stored: StoredVersions,
    /// Page token to the number of stored pages looked at and whether one of
    /// them is usable.
    held: HashMap<String, (usize, bool)>,
}

struct Judged {
    pages: usize,
    tokens: BTreeMap<usize, String>,
    stored_known: bool,
    read_all: bool,
    depth: Depth,
    original: bool,
}

/// [`reuse`] over the stored pages, on a blocking thread.
async fn judge(
    mut state: State,
    judged: Judged,
    cancelled: Arc<AtomicBool>,
) -> Result<(State, Option<Reuse>), CompareError> {
    spawn_blocking(move || {
        let comparison = Comparison {
            pages: judged.pages,
            newer: &judged.tokens,
            stored_known: judged.stored_known,
            read_all: judged.read_all,
        };
        let verdict = reuse(&comparison, judged.depth, |token| {
            if cancelled.load(Ordering::Relaxed) {
                return false;
            }
            let found = state.stored.find(token).len();
            match state.held.get(token) {
                Some(&(seen, held)) if held || seen == found => held,
                _ => {
                    let held = holds_page(&state.stored, token, judged.original);
                    state.held.insert(token.to_owned(), (found, held));
                    held
                }
            }
        });
        // Pages in common that are stored, but not as originals.
        let verdict = match verdict {
            Some(Reuse::Full {
                pages,
                reason: FullReason::NothingShared,
            }) if judged.original
                && judged
                    .tokens
                    .range(..pages)
                    .any(|(_, token)| !state.stored.find(token).is_empty()) =>
            {
                Some(Reuse::Full {
                    pages,
                    reason: FullReason::NoOriginal,
                })
            }
            verdict => verdict,
        };
        (state, verdict)
    })
    .await
    .map_err(|_| CompareError::Interrupted)
}

struct CancelOnDrop(Arc<AtomicBool>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}
