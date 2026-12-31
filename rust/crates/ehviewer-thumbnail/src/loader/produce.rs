//! The steps every route ends in: the bytes and decoding.

use std::sync::Arc;

use ehviewer_reader::decode::decode_with;
use ehviewer_reader::picture::Image;
use ehviewer_spider::Directory;

use super::decode::options;
use super::{Shared, blocking};
use crate::disk::{Stored, is_cacheable};
use crate::downloaded::OLD_NAME;
use crate::error::Error;
use crate::fetch;
use crate::request::{Decode, Request};

pub(super) enum Source {
    /// The disk cache, then the network.
    Remote,
    File {
        directory: Arc<dyn Directory>,
        name: String,
    },
    /// The first page of a gallery without a thumbnail file, as its cover.
    FirstPage {
        directory: Arc<dyn Directory>,
        name: String,
    },
}

/// A decoded image; `None` when the request only warms the disk cache.
pub(super) type Loaded = Option<Arc<Image>>;

impl Shared {
    /// Loads `request` from `source`. A request that only warms the disk cache
    /// ends at once when the disk cache holds its entry, and reads no file.
    pub(super) async fn produce(&self, request: &Request, source: Source) -> Result<Loaded, Error> {
        match source {
            Source::Remote => {
                if request.decode == Decode::Discard {
                    let (disk, probe) = (self.disk.clone(), request.disk_cache_key().to_owned());
                    if blocking(move || disk.contains(&probe)).await? {
                        return Ok(None);
                    }
                }
                let data = self.remote(request).await?;
                self.finish(request, data).await
            }
            Source::File { .. } | Source::FirstPage { .. } if request.decode == Decode::Discard => {
                Ok(None)
            }
            Source::File { directory, name } => {
                let data = blocking(move || directory.read_file(&name))
                    .await?
                    .map_err(Error::Storage)?;
                self.finish(request, Arc::new(data)).await
            }
            Source::FirstPage { directory, name } => self
                .first_page_cover(request, directory, name)
                .await
                .map(Some),
        }
    }

    /// Loads `request` from the disk cache or the network, also returning the
    /// bytes, which the disk cache holds.
    pub(super) async fn produce_with_bytes(
        &self,
        request: &Request,
    ) -> Result<(Loaded, Arc<Vec<u8>>), Error> {
        let data = self.remote(request).await?;
        let image = self.finish(request, Arc::clone(&data)).await?;
        Ok((image, data))
    }

    async fn finish(&self, request: &Request, data: Arc<Vec<u8>>) -> Result<Loaded, Error> {
        match request.decode {
            Decode::Discard => Ok(None),
            Decode::Image => self.decode(request, data).await.map(Some),
        }
    }

    /// The bytes of the request's URL: the disk cache, else the network, whose
    /// cacheable answers the disk cache stores.
    ///
    /// A request has the turn of its disk key from the read to the write, so
    /// the requests of one entry that come during a fetch find its answer in
    /// the disk cache. A request that waited for its turn and finds no entry
    /// gives the turn back before it fetches: the requests behind it fetch at
    /// the same time.
    async fn remote(&self, request: &Request) -> Result<Arc<Vec<u8>>, Error> {
        let key = request.disk_cache_key();
        let turn = self.flights.enter(key).await;
        let (disk, read) = (self.disk.clone(), key.to_owned());
        match blocking(move || disk.read(&read))
            .await?
            .map_err(Error::Storage)?
        {
            Some(Stored::Image(data)) => return Ok(Arc::new(data)),
            Some(Stored::Failure(status)) => return Err(Error::Status(status)),
            None => {}
        }
        let _turn = (!turn.waited()).then_some(turn);
        let fetched = fetch::get(
            &self.engine,
            &request.url,
            self.config.request_timeout,
            self.config.max_body,
        )
        .await?;
        let success = (200..300).contains(&fetched.status);
        if success && fetched.body.is_empty() {
            return Err(Error::Empty);
        }
        let body = Arc::new(fetched.body);
        if is_cacheable(fetched.status) {
            let (disk, write) = (self.disk.clone(), key.to_owned());
            let status = fetched.status;
            let cached = success.then(|| Arc::clone(&body));
            blocking(move || {
                disk.write(
                    &write,
                    status,
                    cached.as_deref().map_or(&[][..], Vec::as_slice),
                )
            })
            .await?
            .map_err(Error::Storage)?;
        }
        if !success {
            return Err(Error::Status(fetched.status));
        }
        Ok(body)
    }

    async fn decode(&self, request: &Request, data: Arc<Vec<u8>>) -> Result<Arc<Image>, Error> {
        let options = options(self.config.device, request);
        let platform = self.platform.clone();
        blocking(move || {
            let content = decode_with(Arc::unwrap_or_clone(data), &options, platform.as_deref())?;
            Ok::<_, Error>(Image::new(content))
        })
        .await?
    }

    pub(super) async fn delete_old(&self, directory: &Arc<dyn Directory>) -> Result<(), Error> {
        let directory = Arc::clone(directory);
        blocking(move || directory.delete(OLD_NAME))
            .await?
            .map_err(Error::Storage)
    }
}
