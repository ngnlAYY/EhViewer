//! The lazy history and local-favorite lists (ops 4xx).
//!
//! Kotlin's `PagingSource` keeps the item count of its first load and asks
//! again on invalidation, like Room's `LimitOffsetPagingSource`. `None` is
//! `LoadResult.Error` for a page that would start before the first item.

use anyhow::{Context as _, Result, anyhow, bail};
use ehviewer_storage::paging::{self, Error, GalleryList, Load};
use serde::{Deserialize, Serialize};

use super::wire::PageWire;
use super::{State, decode, encode};

/// `getRefreshKey`, answered without the database lock: Paging may ask on the
/// main thread.
pub(super) const REFRESH_KEY: i32 = 403;

/// One `load(params)`: the list, the `MATCH` title, `LoadParams` and, after
/// the first load, the count it read.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct LoadArgs {
    pub(super) list: i32,
    pub(super) title: Option<String>,
    pub(super) kind: i32,
    pub(super) key: Option<i32>,
    pub(super) load_size: i32,
    pub(super) item_count: Option<i32>,
}

/// `getRefreshKey(state)`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RefreshKeyArgs {
    pub(super) anchor: Option<i32>,
    pub(super) initial_load_size: i32,
}

/// The first page and the count later loads reuse.
#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct InitialPageWire {
    pub(super) item_count: i32,
    pub(super) page: PageWire,
}

fn list(code: i32) -> Result<GalleryList> {
    match code {
        0 => Ok(GalleryList::History),
        1 => Ok(GalleryList::LocalFavorites),
        _ => bail!("Unknown gallery list"),
    }
}

fn load(args: &LoadArgs) -> Result<Load> {
    let load_size = args.load_size;
    Ok(match args.kind {
        0 => Load::Refresh {
            key: args.key,
            load_size,
        },
        1 => Load::Prepend {
            key: args.key.context("Prepend has no key")?,
            load_size,
        },
        2 => Load::Append {
            key: args.key.context("Append has no key")?,
            load_size,
        },
        _ => bail!("Unknown load kind"),
    })
}

/// `LoadResult.Error` for `NegativeItemsBefore`; any other failure throws.
fn page<T>(result: Result<T, Error>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(Error::NegativeItemsBefore) => Ok(None),
        Err(error) => Err(anyhow!("eh.db: {error}")),
    }
}

pub(super) fn call(state: &mut State, op: i32, args: &[u8]) -> Result<Vec<u8>> {
    let writer = &state.writer;
    match op {
        401 => {
            let args: LoadArgs = decode(args)?;
            let first = paging::initial_load(
                writer,
                list(args.list)?,
                args.title.as_deref(),
                load(&args)?,
            );
            encode(&page(first)?.map(|first| InitialPageWire {
                item_count: first.item_count,
                page: first.page.into(),
            }))
        }
        402 => {
            let args: LoadArgs = decode(args)?;
            let count = args.item_count.context("Later loads need the item count")?;
            let next = paging::non_initial_load(
                writer,
                list(args.list)?,
                args.title.as_deref(),
                load(&args)?,
                count,
            );
            encode(&page(next)?.map(PageWire::from))
        }
        _ => bail!("Unknown eh.db op"),
    }
}

/// Op 403: `getClippedRefreshKey`.
pub(super) fn refresh_key(args: &[u8]) -> Result<Vec<u8>> {
    let args: RefreshKeyArgs = decode(args)?;
    encode(&paging::refresh_key(args.anchor, args.initial_load_size))
}
