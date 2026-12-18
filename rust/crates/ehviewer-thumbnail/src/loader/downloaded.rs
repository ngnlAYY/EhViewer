//! The route of a downloaded gallery's thumbnail.
//!
//! The steps follow `ehviewer_domain::thumbnail_flow`: update the stored key,
//! read the thumbnail file when it exists, else load remotely and copy the
//! cached bytes into the directory.

use std::sync::Arc;

use ehviewer_domain::download_files::page_filename;
use ehviewer_domain::thumbnail_flow::{
    Action, after_cache_write, after_local, after_remote, first_action, needs_key_update,
    uses_downloaded_thumbnail,
};
use ehviewer_net::cache_keys::thumb_key;
use ehviewer_spider::Directory;

use super::produce::Source;
use super::{Loaded, Shared, blocking};
use crate::downloaded::{OLD_NAME, file_name};
use crate::error::Error;
use crate::request::{Download, Request};

impl Shared {
    /// Loads `request` through the download directory of its gallery when it
    /// has one in use, else remotely.
    pub(super) async fn routed(&self, request: &Request) -> Result<Loaded, Error> {
        match request.download.as_ref() {
            Some(download)
                if uses_downloaded_thumbnail(
                    true,
                    download
                        .dirname
                        .as_deref()
                        .is_none_or(|name| name.trim().is_empty()),
                ) =>
            {
                self.downloaded(request, download).await
            }
            _ => self.produce(request, Source::Remote).await,
        }
    }

    async fn downloaded(&self, request: &Request, download: &Download) -> Result<Loaded, Error> {
        let key = thumb_key(&request.url);
        if needs_key_update(download.stored_key.as_deref() == Some(key.as_str())) {
            let (galleries, gid, key) = (Arc::clone(&self.galleries), download.gid, key.clone());
            blocking(move || galleries.record_thumb_key(gid, &key))
                .await?
                .map_err(Error::Storage)?;
        }
        let directory = self
            .directory(download.dirname.as_deref().unwrap_or_default())
            .await;
        let name = file_name(&key)?;
        let different_old_path = name != OLD_NAME;
        let local_exists = match &directory {
            Some(directory) => file_exists(directory, &name).await,
            None => false,
        };
        let fallback = if !local_exists && download.first_page {
            match &directory {
                Some(directory) => first_page(directory).await.map(|name| (name, false)),
                None => None,
            }
        } else {
            None
        };
        let local = if local_exists {
            Some((name.clone(), true))
        } else {
            fallback
        };
        if let (Action::LocalDecode, Some(directory), Some((file, thumbnail))) =
            (first_action(local.is_some()), &directory, local)
        {
            let source = Source::File {
                directory: Arc::clone(directory),
                name: file,
            };
            let result = self.produce(request, source).await;
            let step = after_local(result.is_ok(), thumbnail && different_old_path);
            if step.delete_old {
                self.delete_old(directory).await?;
            }
            if step.action == Action::ReturnResult {
                return result;
            }
        }
        let (result, remote_bytes) = match self.produce_with_bytes(request, Source::Remote).await {
            Ok((loaded, bytes)) => (Ok(loaded), bytes),
            Err(error) => (Err(error), None),
        };
        if let (Action::CacheWrite, Some(directory)) = (
            after_remote(result.is_ok(), directory.is_some()),
            &directory,
        ) && result
            .as_ref()
            .is_ok_and(|loaded| loaded.disk_key.is_some())
        {
            self.copy_cached(request, directory, &name, remote_bytes)
                .await?;
            if after_cache_write(different_old_path).delete_old {
                self.delete_old(directory).await?;
            }
        }
        result
    }

    /// The download directory called `dirname`; `None` when it does not exist
    /// or cannot be looked up.
    async fn directory(&self, dirname: &str) -> Option<Arc<dyn Directory>> {
        let (galleries, dirname) = (Arc::clone(&self.galleries), dirname.to_owned());
        match blocking(move || galleries.directory(&dirname)).await {
            Ok(Ok(directory)) => directory,
            Ok(Err(error)) => {
                log::warn!("download directory unavailable: {error}");
                None
            }
            Err(_) => None,
        }
    }

    /// Overwrites the thumbnail file with the loaded bytes or a disk-cache lookup;
    /// a miss writes nothing.
    async fn copy_cached(
        &self,
        request: &Request,
        directory: &Arc<dyn Directory>,
        name: &str,
        remote_bytes: Option<Arc<Vec<u8>>>,
    ) -> Result<(), Error> {
        let (disk, key) = (self.disk.clone(), request.disk_cache_key().to_owned());
        let (directory, name) = (Arc::clone(directory), name.to_owned());
        blocking(move || match remote_bytes {
            Some(data) => directory.write_file(&name, &data),
            None => match disk.read_data(&key)? {
                Some(data) => directory.write_file(&name, &data),
                None => Ok(()),
            },
        })
        .await?
        .map_err(Error::Storage)
    }
}

/// The first stored page file in `directory`, when it has one.
async fn first_page(directory: &Arc<dyn Directory>) -> Option<String> {
    let directory = Arc::clone(directory);
    blocking(move || {
        let prefix = page_filename(0, '0', "").ok()?;
        let mut names = directory.names().ok()?;
        names.sort();
        names.into_iter().find(|name| {
            name.starts_with(&prefix)
                && !std::path::Path::new(name)
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("tmp"))
        })
    })
    .await
    .ok()
    .flatten()
}

async fn file_exists(directory: &Arc<dyn Directory>, name: &str) -> bool {
    let (directory, name) = (Arc::clone(directory), name.to_owned());
    blocking(move || directory.exists(&name).unwrap_or(false))
        .await
        .unwrap_or(false)
}
