//! Download labels, quick searches and filters (ops 3xx).

use anyhow::{Result, bail};
use ehviewer_storage::lists::{self, DownloadLabel, Filter, QuickSearch};
use serde::Deserialize;

use super::wire::{FilterWire, LabelWire, QuickSearchWire};
use super::{State, decode, done, encode, stored};

/// `searchDownloadLabel(keyword, limit)`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LabelSearchArgs {
    keyword: String,
    limit: i32,
}

pub(super) fn call(state: &mut State, op: i32, args: &[u8]) -> Result<Vec<u8>> {
    let writer = &mut state.writer;
    match op {
        301 => {
            let rows = stored(lists::download_labels(writer))?;
            encode(&rows.into_iter().map(LabelWire::from).collect::<Vec<_>>())
        }
        302 => {
            let row: LabelWire = decode(args)?;
            encode(&LabelWire::from(stored(lists::add_download_label(
                writer,
                &row.into(),
            ))?))
        }
        303 => {
            let rows: Vec<LabelWire> = decode(args)?;
            let rows: Vec<DownloadLabel> = rows.into_iter().map(DownloadLabel::from).collect();
            stored(lists::update_download_labels(writer, &rows))?;
            done()
        }
        304 => {
            let row: LabelWire = decode(args)?;
            stored(lists::remove_download_label(writer, &row.into()))?;
            done()
        }
        305 => {
            let LabelSearchArgs { keyword, limit } = decode(args)?;
            // `EhDB.searchDownloadLabel`: `search("%$keyword%", limit)`.
            let rows = stored(lists::search_download_labels(
                writer,
                &format!("%{keyword}%"),
                limit,
            ))?;
            encode(&rows.into_iter().map(|row| row.label).collect::<Vec<_>>())
        }
        306 => {
            let rows = stored(lists::quick_searches(writer))?;
            encode(
                &rows
                    .into_iter()
                    .map(QuickSearchWire::from)
                    .collect::<Vec<_>>(),
            )
        }
        307 => {
            let row: QuickSearchWire = decode(args)?;
            encode(&stored(lists::insert_quick_search(writer, &row.into()))?)
        }
        308 => {
            let row: QuickSearchWire = decode(args)?;
            stored(lists::remove_quick_search(writer, &row.into()))?;
            done()
        }
        309 => {
            let rows: Vec<QuickSearchWire> = decode(args)?;
            let rows: Vec<QuickSearch> = rows.into_iter().map(QuickSearch::from).collect();
            stored(lists::update_quick_searches(writer, &rows))?;
            done()
        }
        310 => {
            let rows = stored(lists::filters(writer))?;
            encode(&rows.into_iter().map(FilterWire::from).collect::<Vec<_>>())
        }
        311 => {
            let row = Filter::try_from(decode::<FilterWire>(args)?)?;
            encode(&stored(lists::add_filter(writer, &row))?.map(FilterWire::from))
        }
        312 => {
            let row = Filter::try_from(decode::<FilterWire>(args)?)?;
            stored(lists::delete_filter(writer, &row))?;
            done()
        }
        313 => {
            let row = Filter::try_from(decode::<FilterWire>(args)?)?;
            stored(lists::update_filter(writer, &row))?;
            done()
        }
        _ => bail!("Unknown eh.db op"),
    }
}
