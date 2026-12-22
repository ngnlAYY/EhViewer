//! The tag translation database: the dictionary the application keeps in
//! `tag-translations` and refreshes from the published dataset.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use ehviewer_engine::Engine;
use ehviewer_i18n::Locale;
use ehviewer_locks::Locked;
use ehviewer_net::exchange::Plan;
use ehviewer_net::tag_translation::{MAX_INPUT_BYTES, Query, TagIndex, TagSuggestion};
use tokio::sync::watch;

const DAY: Duration = Duration::from_hours(24);
const IDLE_LIMIT: Duration = Duration::from_secs(10);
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
    /// The longest the dataset download may deliver nothing.
    pub idle_limit: Duration,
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
            idle_limit: IDLE_LIMIT,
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
    index: Mutex<Option<Arc<TagIndex>>>,
    /// Whether the application's language is one the dictionary translates to.
    chinese: AtomicBool,
    loads: watch::Sender<()>,
    update: tokio::sync::Mutex<()>,
}

impl TagDatabase {
    /// A dictionary stored in `directory`; nothing is loaded yet.
    #[must_use]
    pub fn new(directory: impl Into<PathBuf>, source: Source) -> Self {
        Self {
            directory: directory.into(),
            source,
            index: Mutex::new(None),
            chinese: AtomicBool::new(false),
            loads: watch::Sender::new(()),
            update: tokio::sync::Mutex::new(()),
        }
    }

    /// Whether a dictionary is loaded.
    #[must_use]
    pub fn initialized(&self) -> bool {
        self.current().is_some()
    }

    /// Follows the language the application shows its texts in. A change is
    /// announced as a load is, since it changes the translations offered.
    pub fn follow_locale(&self, locale: Locale) {
        let chinese = matches!(locale, Locale::ZhCn | Locale::ZhHk | Locale::ZhTw);
        if self.chinese.swap(chinese, Ordering::Relaxed) != chinese {
            self.loads.send_replace(());
        }
    }

    /// Whether the application's language is Chinese, the only one the
    /// dictionary translates to, loaded or not.
    #[must_use]
    pub fn offered(&self) -> bool {
        self.chinese.load(Ordering::Relaxed)
    }

    /// Whether tags are translated: the translations are [offered] and a
    /// dictionary is loaded.
    ///
    /// [offered]: Self::offered
    #[must_use]
    pub fn translatable(&self) -> bool {
        self.offered() && self.initialized()
    }

    /// A receiver that changes with every dictionary loaded from now on, and
    /// with a change of the language that decides [`Self::translatable`].
    #[must_use]
    pub fn loads(&self) -> watch::Receiver<()> {
        self.loads.subscribe()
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
    /// is; otherwise the checksum is fetched. When it is the stored one, the
    /// stored dictionary counts as new for another day; when it differs, the
    /// dataset is downloaded into a staging file, parsed, and moved into place
    /// together with its checksum. One refresh runs at a time. A failure is
    /// logged and leaves the loaded dictionary as it was.
    pub async fn refresh(&self, engine: &Engine) {
        let _running = self.update.lock().await;
        match self.update(engine).await {
            Err(Error::Io(io::ErrorKind::NotFound)) | Ok(()) => {}
            Err(error) => log::error!("{error}"),
        }
    }

    async fn update(&self, engine: &Engine) -> Result<(), Error> {
        let directory = self.directory.clone();
        let data = directory.join(format!("{}{DATA_SUFFIX}", self.source.data_file));
        let checksum = directory.join(&self.source.checksum_file);
        let initialized = self.initialized();
        let data_for_load = data.clone();
        let checksum_for_load = checksum.clone();
        let (loaded, fresh, current) = blocking(move || -> Result<_, Error> {
            fs::create_dir_all(&directory)?;
            if !initialized {
                match load_stored(&data_for_load) {
                    Ok((index, modified)) => {
                        let is_fresh = recent(modified);
                        let current = (!is_fresh)
                            .then(|| fs::read_to_string(&checksum_for_load).ok())
                            .flatten();
                        return Ok((Some(index), is_fresh, current));
                    }
                    Err(Error::Io(io::ErrorKind::NotFound)) => {}
                    Err(error) => log::error!("{error}"),
                }
            }
            let current = initialized
                .then(|| fs::read_to_string(&checksum_for_load).ok())
                .flatten();
            Ok((None, false, current))
        })
        .await??;
        if let Some(index) = loaded {
            self.publish(index);
        }
        if fresh {
            return Ok(());
        }
        let published = self.fetch_text(engine, &self.source.checksum_url).await?;
        if current.as_deref() == Some(published.as_str()) {
            blocking(move || touch(&data)).await??;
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
        let _ = blocking(move || {
            let _ = fs::remove_file(&staging_data);
            let _ = fs::remove_file(&staging_checksum);
        })
        .await;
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
        let staging_data = staging[0].to_path_buf();
        let staging_checksum = staging[1].to_path_buf();
        let target_data = target[0].to_path_buf();
        let target_checksum = target[1].to_path_buf();
        let published = published.to_owned();
        let index = blocking(move || -> Result<TagIndex, Error> {
            let index = open(&staging_data)?;
            fs::write(&staging_checksum, published)?;
            fs::rename(&staging_data, &target_data)?;
            fs::rename(&staging_checksum, &target_checksum)?;
            Ok(index)
        })
        .await??;
        self.publish(index);
        Ok(())
    }

    fn publish(&self, index: TagIndex) {
        *self.index.locked() = Some(Arc::new(index));
        self.loads.send_replace(());
    }

    fn current(&self) -> Option<Arc<TagIndex>> {
        self.index.locked().clone()
    }

    async fn fetch_text(&self, engine: &Engine, url: &str) -> Result<String, Error> {
        let response = engine.transport().send(&Plan::get(url, None), None).await?;
        if response.is_success() {
            Ok(response.text())
        } else {
            Err(Error::Status(response.status))
        }
    }

    /// Waits for one step of the download, at most the idle limit.
    async fn within_idle<T>(
        &self,
        step: impl Future<Output = Result<T, ehviewer_http::Error>>,
    ) -> Result<T, Error> {
        tokio::time::timeout(self.source.idle_limit, step)
            .await
            .map_err(|_| ehviewer_http::Error::Timeout)?
            .map_err(Error::Http)
    }

    /// Streams the dataset into `target`, at most `max_bytes` of it.
    async fn fetch_data(&self, engine: &Engine, target: &Path) -> Result<(), Error> {
        let plan = Plan::get(self.source.data_url.as_str(), None);
        let mut download = self
            .within_idle(engine.transport().stream(&plan, None))
            .await?;
        if !(200..300).contains(&download.status) {
            return Err(Error::Status(download.status));
        }
        let target_owned = target.to_path_buf();
        let mut file = Some(blocking(move || File::create(target_owned)).await??);
        let mut total = 0_u64;
        while let Some(chunk) = self.within_idle(download.chunk()).await? {
            total += chunk.len() as u64;
            if total > self.source.max_bytes {
                return Err(Error::TooLarge);
            }
            let mut handle = file.take().expect("staging file open");
            file = Some(
                blocking(move || -> io::Result<File> {
                    handle.write_all(&chunk)?;
                    Ok(handle)
                })
                .await??,
            );
        }
        let handle = file.take().expect("staging file open");
        blocking(move || handle.sync_all()).await??;
        Ok(())
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Error> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| Error::Io(io::ErrorKind::Interrupted))
}

fn load_stored(path: &Path) -> Result<(TagIndex, SystemTime), Error> {
    let index = open(path)?;
    let modified = fs::metadata(path).and_then(|metadata| metadata.modified())?;
    Ok((index, modified))
}

fn open(path: &Path) -> Result<TagIndex, Error> {
    TagIndex::parse(File::open(path)?, true).map_err(|_| Error::Dataset)
}

fn staging(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(STAGING_SUFFIX);
    name.into()
}

/// Sets the modification time of the file at `path` to now.
fn touch(path: &Path) -> io::Result<()> {
    File::options()
        .write(true)
        .open(path)?
        .set_modified(SystemTime::now())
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
