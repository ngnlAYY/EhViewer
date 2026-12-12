//! `EhDB.exportDB` and `EhDB.importDB` (ops 6xx).
//!
//! Kotlin moves bytes between the user's document and local files; Rust writes
//! the export and merges the import. An import keeps the steps that finished
//! before a failure, like the original, so its result reports both.

use std::fs::{File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use ehviewer_storage::backup;
use serde::{Deserialize, Serialize};

use super::wire::{DownloadInfoWire, LabelWire};
use super::{State, decode, encode, stored};

/// `importDB`: the copied backup and the scratch path Room used (`tmp.db`).
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ImportArgs {
    pub(super) source: String,
    pub(super) scratch: String,
}

/// What the import added, for `DownloadManager`'s lists, and its failure.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ImportedWire {
    pub(super) labels: Vec<LabelWire>,
    pub(super) downloads: Vec<DownloadInfoWire>,
    pub(super) error: Option<String>,
}

pub(super) fn call(state: &mut State, op: i32, args: &[u8]) -> Result<Vec<u8>> {
    match op {
        601 => {
            let path: String = decode(args)?;
            let mut file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&path)
                .context("Export file cannot be created")?;
            let written = stored(backup::export(&mut state.writer, &mut file))?;
            file.sync_all().context("Export file cannot be written")?;
            encode(&written)
        }
        602 => {
            let ImportArgs { source, scratch } = decode(args)?;
            let mut source = File::open(&source).context("Backup cannot be read")?;
            let (imported, result) = backup::import(
                &mut state.writer,
                &mut source,
                Path::new(&scratch),
                &state.platform,
            );
            encode(&ImportedWire {
                labels: imported.labels.into_iter().map(LabelWire::from).collect(),
                downloads: imported
                    .downloads
                    .into_iter()
                    .map(DownloadInfoWire::from)
                    .collect(),
                error: result.err().map(|error| error.to_string()),
            })
        }
        _ => bail!("Unknown eh.db op"),
    }
}
