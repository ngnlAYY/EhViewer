//! The download of the update package.
//!
//! The package is staged beside its destination and published only when it
//! is complete: the body is written to a scratch file, an update ZIP is
//! extracted to a second one, and the APK must declare the running
//! application's id. Every scratch file is deleted when the download ends,
//! fails or is cancelled by dropping its future, and the destination is
//! replaced by a rename, so it holds either the previous file or the new
//! package. A package over its limit (at most 512 MiB), an empty body, a response slower than the
//! configured speed and a failing status are errors.

mod body;

use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;

use ehviewer_archive::update_package::{self, MAX_PACKAGE_BYTES};
use ehviewer_http::{Credentials, Transport};
use tempfile::{Builder, NamedTempFile};

use crate::Error;
use crate::source::get;
use body::Body;

/// The clocks of a download.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Timing {
    /// How long the response head may take.
    pub connect: Duration,
    /// The length of the rolling window the speed is measured over.
    pub speed_window: Duration,
    /// How often the speed is compared with the minimum.
    pub speed_sample: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            speed_window: Duration::from_secs(2),
            speed_sample: Duration::from_secs(1),
        }
    }
}

/// How far a download has come.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Progress {
    /// The bytes received so far.
    pub received: u64,
    /// The length the server announced, when it did.
    pub total: Option<u64>,
    /// The bytes of the chunk that was just received.
    pub chunk: usize,
}

/// What a download is for and how it is watched.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    /// The URL of the package; one ending in `zip` is an update ZIP that
    /// holds the APK, any other is the APK.
    pub url: &'a str,
    /// The file the complete APK is published as.
    pub target: &'a Path,
    /// The application id the APK must declare.
    pub package: &'a str,
    /// The most bytes the download may have, from 1 to [`MAX_PACKAGE_BYTES`].
    pub limit: u64,
    /// The slowest acceptable speed in bytes per second; zero accepts any.
    pub min_speed: i64,
    /// The clocks of the download.
    pub timing: Timing,
}

/// Downloads the package of `request` and publishes it as `request.target`,
/// calling `progress` after every chunk. Dropping the future cancels the
/// download and removes what it staged.
///
/// # Errors
/// [`Error::ConnectTimeout`], [`Error::Status`], [`Error::LowSpeed`],
/// [`Error::TooLarge`], [`Error::Empty`], `Error::Io` of `InvalidInput` for a limit
/// outside its range, the transport's and the file system's
/// errors, [`Error::Package`] for a ZIP without exactly one usable APK, and
/// [`Error::WrongPackage`] for an APK of another application.
pub async fn fetch(
    transport: &Transport,
    credentials: Option<&Credentials>,
    request: Request<'_>,
    mut progress: impl FnMut(Progress),
) -> Result<(), Error> {
    if !(1..=MAX_PACKAGE_BYTES).contains(&request.limit) {
        return Err(Error::Io(std::io::ErrorKind::InvalidInput));
    }
    let zip = request.url.ends_with("zip");
    let directory = request
        .target
        .parent()
        .ok_or(Error::Io(std::io::ErrorKind::InvalidInput))?;
    let accept = (!zip).then_some("application/octet-stream");
    let download = tokio::time::timeout(
        request.timing.connect,
        transport.stream(&get(request.url, accept), credentials),
    )
    .await
    .map_err(|_| Error::ConnectTimeout)??;
    if !(200..300).contains(&download.status) {
        return Err(Error::Status(download.status));
    }
    let mut body = Body::new(download, &request.timing, request.min_speed);
    let dir_owned = directory.to_owned();
    let mut staged = tokio::task::spawn_blocking(move || scratch("update-download-", &dir_owned))
        .await
        .map_err(|_| Error::Io(std::io::ErrorKind::Interrupted))??;
    let mut count = 0_u64;
    while let Some(chunk) = body.next().await? {
        let len = chunk.len();
        count += u64::try_from(len).unwrap_or(u64::MAX);
        if count > request.limit {
            return Err(Error::TooLarge);
        }
        let mut handle = staged;
        staged = tokio::task::spawn_blocking(move || -> Result<NamedTempFile, Error> {
            handle.write_all(&chunk)?;
            Ok(handle)
        })
        .await
        .map_err(|_| Error::Io(std::io::ErrorKind::Interrupted))??;
        progress(body.progress(len));
    }
    if count == 0 {
        return Err(Error::Empty);
    }
    let package = request.package.to_owned();
    let target = request.target.to_owned();
    let directory = directory.to_owned();
    let finished = tokio::task::spawn_blocking(move || -> Result<(), Error> {
        staged.as_file().sync_all()?;
        let finished = complete(staged, &directory, zip, &package)?;
        match finished.persist(target) {
            Ok(_) => Ok(()),
            Err(error) => Err(Error::Io(error.error.kind())),
        }
    })
    .await;
    match finished {
        Ok(result) => result,
        Err(_) => Err(Error::Io(std::io::ErrorKind::Interrupted)),
    }
}

/// The APK of the staged download: the download itself, or the one member of
/// an update ZIP extracted to a second scratch file in `directory`.
fn complete(
    mut download: NamedTempFile,
    directory: &Path,
    zip: bool,
    package: &str,
) -> Result<NamedTempFile, Error> {
    let mut apk = if zip {
        let mut apk = scratch("update-apk-", directory)?;
        download.as_file_mut().seek(SeekFrom::Start(0))?;
        update_package::extract_apk_to_file(download.as_file_mut(), apk.as_file_mut())?;
        let size = apk.as_file().metadata()?.len();
        if !(1..=MAX_PACKAGE_BYTES).contains(&size) {
            return Err(Error::TooLarge);
        }
        apk
    } else {
        download
    };
    crate::install::ensure_package(apk.as_file_mut(), package)?;
    Ok(apk)
}

fn scratch(prefix: &str, directory: &Path) -> Result<NamedTempFile, Error> {
    Ok(Builder::new()
        .prefix(prefix)
        .suffix(".tmp")
        .tempfile_in(directory)?)
}

#[cfg(test)]
mod tests;
