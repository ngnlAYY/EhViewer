//! Downloads, their directories, artists and group counts (ops 2xx).

use anyhow::{Result, bail};
use ehviewer_storage::downloads::{self, Artist, Download, DownloadInfo, GroupCount};
use serde::Deserialize;

use super::wire::{ArtistWire, DirnameWire, DownloadInfoWire, DownloadWire, GroupCountWire};
use super::{State, decode, done, encode, stored};

/// `putDownloadArtist(gid, artists)`: `deleteByGid(gid)`, then each artist
/// with its own `GID`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ArtistsArgs {
    gid: i64,
    artists: Vec<ArtistWire>,
}

fn groups(rows: Vec<GroupCount>) -> Vec<GroupCountWire> {
    rows.into_iter().map(GroupCountWire::from).collect()
}

pub(super) fn call(state: &mut State, op: i32, args: &[u8]) -> Result<Vec<u8>> {
    let writer = &mut state.writer;
    match op {
        201 => {
            let rows = stored(downloads::download_infos(writer))?;
            encode(
                &rows
                    .into_iter()
                    .map(DownloadInfoWire::from)
                    .collect::<Vec<_>>(),
            )
        }
        202 => {
            let rows: Vec<DownloadWire> = decode(args)?;
            let rows: Vec<Download> = rows.into_iter().map(Download::from).collect();
            stored(downloads::update_downloads(writer, &rows))?;
            done()
        }
        203 => {
            let row: DownloadInfoWire = decode(args)?;
            stored(downloads::put_download_info(writer, &row.into()))?;
            done()
        }
        204 => {
            let rows: Vec<DownloadInfoWire> = decode(args)?;
            let rows: Vec<DownloadInfo> = rows.into_iter().map(DownloadInfo::from).collect();
            stored(downloads::remove_download_infos(writer, &rows))?;
            done()
        }
        205 => {
            let row = stored(downloads::dirname(writer, decode(args)?))?;
            encode(&row.map(|row| row.dirname))
        }
        206 => {
            let row: DirnameWire = decode(args)?;
            stored(downloads::put_dirname(writer, &row.into()))?;
            done()
        }
        207 => {
            stored(downloads::remove_dirname(writer, decode(args)?))?;
            done()
        }
        208 => encode(&groups(stored(downloads::count_by_label(writer))?)),
        209 => encode(&groups(stored(downloads::count_by_artist(writer))?)),
        210 => {
            let ArtistsArgs { gid, artists } = decode(args)?;
            let artists: Vec<Artist> = artists.into_iter().map(Artist::from).collect();
            stored(downloads::put_download_artists(writer, gid, &artists))?;
            done()
        }
        _ => bail!("Unknown eh.db op"),
    }
}
