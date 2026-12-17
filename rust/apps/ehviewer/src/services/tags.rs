//! The tag translation database: the dictionary the application keeps in
//! `tag-translations` and refreshes from the published dataset.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime};

use ehviewer_engine::Engine;
use ehviewer_net::exchange::{Method, Plan};
use ehviewer_net::tag_translation::{MAX_INPUT_BYTES, Query, TagIndex, TagSuggestion};

const DAY: Duration = Duration::from_hours(24);
/// The suffix of the cached dataset, which holds the published JSON.
const DATA_SUFFIX: &str = ".rust-v1";
const STAGING_SUFFIX: &str = ".tmp";

/// Where the dataset and its checksum are published and kept.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Source {
    /// The name of the file that keeps the checksum of the stored dataset.
    pub checksum_file: String,
    /// The URL of the published checksum.
    pub checksum_url: String,
    /// The name of the file that keeps the dataset (a suffix names the
    /// published form).
    pub data_file: String,
    /// The URL of the published dataset.
    pub data_url: String,
    /// The most bytes of dataset accepted.
    pub max_bytes: u64,
}

impl Source {
    /// The Chinese tag translations of the `EhTagTranslation` project.
    #[must_use]
    pub fn translations() -> Self {
        Self {
            checksum_file: "tag-translations-zh-rCN.json.sha1".to_owned(),
            checksum_url:
                "https://raw.githubusercontent.com/EhTagTranslation/DatabaseReleases/refs/heads/master/sha"
                    .to_owned(),
            data_file: "tag-translations-zh-rCN.json".to_owned(),
            data_url:
                "https://raw.githubusercontent.com/EhTagTranslation/DatabaseReleases/refs/heads/master/db.text.json"
                    .to_owned(),
            max_bytes: MAX_INPUT_BYTES,
        }
    }
}

/// Why the dictionary could not be refreshed. The text carries no URL.
#[derive(Debug)]
pub enum Error {
    /// A file could not be read, written or moved.
    Io(io::ErrorKind),
    /// The request failed.
    Http(ehviewer_http::Error),
    /// The server answered with this status.
    Status(u16),
    /// The dataset is longer than the limit.
    TooLarge,
    /// The dataset is not a dictionary.
    Dataset,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(kind) => write!(f, "tag translation file: {kind}"),
            Self::Http(error) => write!(f, "tag translation request: {error}"),
            Self::Status(status) => write!(f, "tag translation request answered {status}"),
            Self::TooLarge => f.write_str("tag translation dataset exceeds its limit"),
            Self::Dataset => f.write_str("tag translation dataset is not a dictionary"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}

impl From<ehviewer_http::Error> for Error {
    fn from(error: ehviewer_http::Error) -> Self {
        Self::Http(error)
    }
}

/// The dictionary of tag translations, loaded from the stored dataset and
/// replaced when the published checksum changes.
pub struct TagDatabase {
    directory: PathBuf,
    source: Source,
    index: RwLock<Option<Arc<TagIndex>>>,
    update: tokio::sync::Mutex<()>,
}

impl TagDatabase {
    /// A dictionary stored in `directory`; nothing is loaded yet.
    #[must_use]
    pub fn new(directory: impl Into<PathBuf>, source: Source) -> Self {
        Self {
            directory: directory.into(),
            source,
            index: RwLock::new(None),
            update: tokio::sync::Mutex::new(()),
        }
    }

    /// Whether a dictionary is loaded.
    #[must_use]
    pub fn initialized(&self) -> bool {
        self.current().is_some()
    }

    /// The translation of `tag` under the namespace `prefix`, when the
    /// dictionary has one.
    #[must_use]
    pub fn translation(&self, prefix: &str, tag: &str) -> Option<String> {
        self.current()?.translation(prefix, tag).map(str::to_owned)
    }

    /// The suggestions for `query`; none while no dictionary is loaded.
    #[must_use]
    pub fn suggest(&self, query: &Query) -> Vec<TagSuggestion> {
        self.current()
            .map_or_else(Vec::new, |index| index.suggest(query))
    }

    /// Loads the stored dictionary and replaces it when the published
    /// checksum differs: a stored dictionary newer than a day is used as it
    /// is; otherwise the checksum is fetched and, when it differs from the
    /// stored one, the dataset is downloaded into a staging file, parsed,
    /// and moved into place together with its checksum. One refresh runs at a
    /// time. A failure is logged and leaves the loaded dictionary as it was.
    pub async fn refresh(&self, engine: &Engine) {
        let _running = self.update.lock().await;
        match self.update(engine).await {
            Err(Error::Io(io::ErrorKind::NotFound)) | Ok(()) => {}
            Err(error) => log::error!("{error}"),
        }
    }

    async fn update(&self, engine: &Engine) -> Result<(), Error> {
        fs::create_dir_all(&self.directory)?;
        let data = self
            .directory
            .join(format!("{}{DATA_SUFFIX}", self.source.data_file));
        let checksum = self.directory.join(&self.source.checksum_file);
        if !self.initialized() {
            match self.load(&data) {
                Ok(stored) if recent(stored) => return Ok(()),
                Ok(_) | Err(Error::Io(io::ErrorKind::NotFound)) => {}
                Err(error) => log::error!("{error}"),
            }
        }
        let current = if self.initialized() {
            fs::read_to_string(&checksum).ok()
        } else {
            None
        };
        let published = self.fetch_text(engine, &self.source.checksum_url).await?;
        if current.as_deref() == Some(published.as_str()) {
            return Ok(());
        }
        let staging_data = staging(&data);
        let staging_checksum = staging(&checksum);
        let outcome = self
            .replace(
                engine,
                &published,
                [&staging_data, &staging_checksum],
                [&data, &checksum],
            )
            .await;
        let _ = fs::remove_file(&staging_data);
        let _ = fs::remove_file(&staging_checksum);
        outcome
    }

    /// Downloads the dataset into `staging[0]`, checks it, and moves the
    /// staged files over `target`.
    async fn replace(
        &self,
        engine: &Engine,
        published: &str,
        staging: [&Path; 2],
        target: [&Path; 2],
    ) -> Result<(), Error> {
        self.fetch_data(engine, staging[0]).await?;
        let index = open(staging[0])?;
        fs::write(staging[1], published)?;
        fs::rename(staging[0], target[0])?;
        fs::rename(staging[1], target[1])?;
        self.publish(index);
        Ok(())
    }

    /// Loads the dataset in `path` and returns its modification time.
    fn load(&self, path: &Path) -> Result<SystemTime, Error> {
        let index = open(path)?;
        let modified = fs::metadata(path).and_then(|metadata| metadata.modified());
        self.publish(index);
        Ok(modified?)
    }

    fn publish(&self, index: TagIndex) {
        *self
            .index
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::new(index));
    }

    fn current(&self) -> Option<Arc<TagIndex>> {
        self.index
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    async fn fetch_text(&self, engine: &Engine, url: &str) -> Result<String, Error> {
        let response = engine.transport().send(&plan(url), None).await?;
        if response.is_success() {
            Ok(response.text())
        } else {
            Err(Error::Status(response.status))
        }
    }

    /// Streams the dataset into `target`, at most `max_bytes` of it.
    async fn fetch_data(&self, engine: &Engine, target: &Path) -> Result<(), Error> {
        let mut download = engine
            .transport()
            .stream(&plan(&self.source.data_url), None)
            .await?;
        if !(200..300).contains(&download.status) {
            return Err(Error::Status(download.status));
        }
        let mut file = File::create(target)?;
        let mut total = 0_u64;
        while let Some(chunk) = download.chunk().await? {
            total += chunk.len() as u64;
            if total > self.source.max_bytes {
                return Err(Error::TooLarge);
            }
            file.write_all(&chunk)?;
        }
        Ok(file.sync_all()?)
    }
}

fn plan(url: &str) -> Plan {
    Plan {
        method: Method::Get,
        url: url.to_owned(),
        referer: None,
        origin: None,
        form: Vec::new(),
        follow_redirects: true,
        attempts: 1,
        accept: None,
    }
}

fn open(path: &Path) -> Result<TagIndex, Error> {
    TagIndex::parse(io::BufReader::new(File::open(path)?), true).map_err(|_| Error::Dataset)
}

fn staging(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(STAGING_SUFFIX);
    name.into()
}

/// Whether a file modified at `modified` is less than a day old.
fn recent(modified: SystemTime) -> bool {
    match SystemTime::now().duration_since(modified) {
        Ok(age) => age < DAY,
        Err(_) => true,
    }
}

#[cfg(test)]
mod tests;
