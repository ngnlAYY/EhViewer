//! Room's invalidation tracker for Kotlin's Flows and paging sources (ops 5xx).
//!
//! Kotlin names an observed set by code, never by table names, so the sets stay
//! the generated ones (`invalidation::observed`).

use anyhow::{Result, anyhow, bail};
use ehviewer_storage::invalidation::{self, observed};

use super::{State, decode, done, encode};

fn tables(kind: i32) -> Result<&'static [&'static str]> {
    Ok(match kind {
        0 => observed::PROGRESS_PAGE,
        1 => observed::DOWNLOADS_BY_LABEL,
        2 => observed::DOWNLOADS_BY_ARTIST,
        3 => observed::LOCAL_FAVORITE_COUNT,
        4 => observed::HISTORY_PAGES,
        5 => observed::HISTORY_TITLE_PAGES,
        6 => observed::LOCAL_FAVORITE_PAGES,
        7 => observed::LOCAL_FAVORITE_TITLE_PAGES,
        _ => bail!("Unknown observed tables"),
    })
}

pub(super) fn call(state: &mut State, op: i32, args: &[u8]) -> Result<Vec<u8>> {
    match op {
        501 => {
            let subscription = invalidation::subscribe(&mut state.writer, tables(decode(args)?)?)
                .map_err(|error| anyhow!("eh.db: {error}"))?;
            let id = state.next_subscription;
            state.next_subscription += 1;
            state.subscriptions.insert(id, subscription);
            encode(&id)
        }
        502 => {
            if let Some(subscription) = state.subscriptions.remove(&decode(args)?) {
                invalidation::unsubscribe(&mut state.writer, subscription);
            }
            done()
        }
        503 => {
            let changed = invalidation::take(&mut state.writer);
            let ids: Vec<i64> = state
                .subscriptions
                .iter()
                .filter(|(_, subscription)| {
                    changed
                        .iter()
                        .any(|invalidation| invalidation.subscription == **subscription)
                })
                .map(|(id, _)| *id)
                .collect();
            encode(&ids)
        }
        _ => bail!("Unknown eh.db op"),
    }
}
