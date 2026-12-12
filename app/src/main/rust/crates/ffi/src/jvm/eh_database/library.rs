//! Galleries, history, local favorites and reading progress (ops 1xx).

use anyhow::{Result, bail};
use ehviewer_storage::library::{self, Gallery, Progress};
use serde::Deserialize;

use super::wire::GalleryWire;
use super::{State, decode, done, encode, now, stored};

/// `putReadProgress(gid, page)`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProgressArgs {
    gid: i64,
    page: i32,
}

/// `updateFavoriteSlot(gid, slot)`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SlotArgs {
    gid: i64,
    slot: i32,
}

fn galleries(args: &[u8]) -> Result<Vec<Gallery>> {
    let rows: Vec<GalleryWire> = decode(args)?;
    Ok(rows.into_iter().map(Gallery::from).collect())
}

pub(super) fn call(state: &mut State, op: i32, args: &[u8]) -> Result<Vec<u8>> {
    let writer = &mut state.writer;
    match op {
        101 => {
            let row: GalleryWire = decode(args)?;
            stored(library::put_gallery(writer, &row.into()))?;
            done()
        }
        102 => {
            stored(library::update_galleries(writer, &galleries(args)?))?;
            done()
        }
        103 => encode(&stored(library::progress_page(writer, decode(args)?))?),
        104 => {
            let ProgressArgs { gid, page } = decode(args)?;
            stored(library::put_read_progress(writer, &Progress { gid, page }))?;
            done()
        }
        105 => {
            stored(library::clear_progress(writer))?;
            done()
        }
        106 => encode(&stored(library::random_local_favorite(writer))?.map(GalleryWire::from)),
        107 => {
            let gids: Vec<i64> = decode(args)?;
            stored(library::remove_local_favorites(writer, &gids))?;
            done()
        }
        108 => encode(&stored(library::is_local_favorite(writer, decode(args)?))?),
        109 => {
            stored(library::put_local_favorites(writer, &galleries(args)?, now))?;
            done()
        }
        110 => encode(&stored(library::local_favorite_count(writer))?),
        111 => {
            let row: GalleryWire = decode(args)?;
            stored(library::put_history(writer, &row.into(), now()))?;
            done()
        }
        112 => {
            let SlotArgs { gid, slot } = decode(args)?;
            stored(library::update_favorite_slot(writer, gid, slot))?;
            done()
        }
        113 => {
            stored(library::delete_history(writer, decode(args)?))?;
            done()
        }
        114 => {
            stored(library::clear_history(writer))?;
            done()
        }
        _ => bail!("Unknown eh.db op"),
    }
}
