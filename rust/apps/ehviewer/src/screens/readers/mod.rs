//! The reader screen's side of the host over the services.

use std::fs::File;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ehviewer_data::Data;
use ehviewer_data::clock::Clock;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::reader_navigation::reads_progress;
use ehviewer_download::Manager;
use ehviewer_effects::port::Effects;
use ehviewer_effects::request::Uri;
use ehviewer_effects::sdk::Sdk;
use ehviewer_locks::Locked as _;
use ehviewer_net::gallery::request::{Navigation, navigation_url};
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_reader::archive::{ArchiveFile, Opening, PasswordPrompt};
use ehviewer_reader::loader::{PageLoader, ReadProgress};
use ehviewer_screens::env::{Archive, Failure, Locked, Opened, Platform, Readers, Work};
use ehviewer_screens::reader::{Choice, Flag, ReaderSettings, Setting};
use ehviewer_spider::Gallery;
use tokio::runtime::Handle;

use crate::services::{EventNotices, Loaders, Locations, VisitLog};

use super::blocking::offload;
use super::detail_reads;
use super::failure::{failure, logged};
use super::settings_read;

mod downloaded;
#[cfg(test)]
mod tests;

/// The reader's loaders, settings and progress over the services.
pub(super) struct Viewers {
    pub data: Arc<Data>,
    /// Where the event pane of a detail page is posted.
    pub notices: Option<Arc<dyn EventNotices>>,
    /// The visits that may still be on their way into the history: a reading
    /// position is stored after the gallery it belongs to.
    pub visits: VisitLog,
    pub downloads: Arc<Manager>,
    pub loaders: Loaders,
    pub settings: SharedPreferences,
    pub effects: Arc<dyn Effects>,
    pub locations: Arc<dyn Locations>,
    pub clock: Arc<dyn Clock>,
    pub handle: Handle,
    pub temp: Option<PathBuf>,
}

/// A locked archive: the prompt that checks passwords and, once one is
/// accepted, builds the loader.
struct Unlock {
    prompt: Arc<Mutex<Option<PasswordPrompt>>>,
    settings: SharedPreferences,
}

impl Locked for Unlock {
    fn try_password(&self, password: String) -> Work<Result<bool, Failure>> {
        let prompt = Arc::clone(&self.prompt);
        let settings = self.settings.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                let mut prompt = prompt.locked();
                let prompt = prompt
                    .as_mut()
                    .ok_or_else(|| Failure::new("the archive is open"))?;
                let accepted = prompt.provide_password(&password).map_err(failure)?;
                if accepted {
                    downloaded::save_password(&settings, &password);
                }
                Ok(accepted)
            })
            .await
            .map_err(failure)?
        })
    }

    fn open(&self) -> Work<Result<PageLoader, Failure>> {
        let prompt = Arc::clone(&self.prompt);
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                let prompt = prompt
                    .locked()
                    .take()
                    .ok_or_else(|| Failure::new("the archive is open"))?;
                prompt
                    .into_opened()
                    .map(|opened| opened.loader)
                    .map_err(failure)
            })
            .await
            .map_err(failure)?
        })
    }
}

/// The gallery the reader is asked for: as the application holds it, as the
/// database keeps it, or else as the site shows it, which records the visit
/// that keeps it. A reader restored in a new process has nothing in memory.
async fn known_gallery(
    data: &Arc<Data>,
    notices: Option<Arc<dyn EventNotices>>,
    downloads: &Manager,
    visits: &VisitLog,
    gallery_id: i64,
    token: String,
) -> Result<GalleryItemSummary, Failure> {
    let held = data
        .cached_detail(gallery_id)
        .map(|page| page.detail.gallery_info.clone())
        .or_else(|| data.listed(gallery_id))
        .or_else(|| {
            downloads
                .library()
                .item(gallery_id)
                .map(|item| item.summary())
        });
    if let Some(gallery) = held {
        return Ok(gallery);
    }
    let database = Arc::clone(data);
    let stored = offload(move || database.stored_summary(gallery_id).map_err(failure)).await?;
    if let Some(gallery) = stored {
        return Ok(gallery);
    }
    let url = navigation_url(
        data.settings().gallery_site_or_default(),
        &Navigation::Detail {
            gid: gallery_id,
            token,
            index: 0,
            all_comments: false,
        },
    );
    let page = detail_reads::read(data, notices, &url)
        .await
        .map_err(failure)?;
    let gallery = page.detail.gallery_info.clone();
    data.cache_detail(page);
    visits.record(gallery.clone());
    Ok(gallery)
}

impl Readers for Viewers {
    fn open_gallery(
        &self,
        gallery_id: i64,
        token: String,
        page: i32,
    ) -> Work<Result<Opened, Failure>> {
        let visits = self.visits.clone();
        let data = Arc::clone(&self.data);
        let notices = self.notices.clone();
        let loaders = self.loaders.clone();
        let downloads = Arc::clone(&self.downloads);
        let settings = self.settings.clone();
        let temp = self.temp.clone();
        Box::pin(async move {
            let gallery =
                known_gallery(&data, notices, &downloads, &visits, gallery_id, token).await?;
            let (start, downloaded) = {
                let data = Arc::clone(&data);
                let downloads = Arc::clone(&downloads);
                let loaders = loaders.clone();
                let gallery = gallery.clone();
                let temp = temp;
                offload(move || {
                    let start = if reads_progress(page) {
                        logged("reading progress", data.read_page(gallery_id)).unwrap_or_default()
                    } else {
                        page
                    };
                    let start = usize::try_from(start).unwrap_or(0);
                    let held =
                        downloaded::archive_of(downloads.library(), &gallery, temp.as_deref())
                            .map_err(failure)?;
                    let loader = if let Some((file, name)) = held {
                        match loaders
                            .downloaded(
                                file,
                                name,
                                &gallery,
                                start,
                                &downloaded::saved_passwords(&settings),
                            )
                            .map_err(failure)?
                        {
                            Opening::Ready(opened) => Some(opened.loader),
                            Opening::PasswordRequired(_) => {
                                return Err(Failure::new(
                                    "the downloaded archive asks for a password",
                                ));
                            }
                        }
                    } else {
                        None
                    };
                    Ok((start, loader))
                })
                .await?
            };
            let loader = if let Some(loader) = downloaded {
                loader
            } else {
                loaders
                    .gallery(
                        Gallery {
                            summary: gallery.clone(),
                            tag_groups: None,
                        },
                        start,
                    )
                    .await
                    .map_err(failure)?
            };
            Ok(Opened { loader, gallery })
        })
    }

    fn open_archive(&self, source: String) -> Work<Result<Archive, Failure>> {
        let loaders = self.loaders.clone();
        let effects = Arc::clone(&self.effects);
        let settings = self.settings.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                let file = if source.starts_with("content://") {
                    effects.open_for_read(&Uri::new(source.as_str()))
                } else {
                    File::open(&source)
                }
                .map_err(failure)?;
                // A content address names its file by an opaque or encoded id.
                let provided = source
                    .starts_with("content://")
                    .then(|| effects.display_name(&Uri::new(source.as_str())))
                    .flatten();
                let name = provided
                    .unwrap_or_else(|| source.rsplit('/').next().unwrap_or(&source).to_owned());
                let archive = ArchiveFile {
                    file,
                    name,
                    gallery: None,
                };
                let saved = downloaded::saved_passwords(&settings);
                match loaders.archive(archive, &saved).map_err(failure)? {
                    Opening::Ready(opened) => Ok(Archive::Ready(opened.loader)),
                    Opening::PasswordRequired(prompt) => Ok(Archive::Locked(Arc::new(Unlock {
                        prompt: Arc::new(Mutex::new(Some(*prompt))),
                        settings,
                    }))),
                }
            })
            .await
            .map_err(failure)?
        })
    }

    fn settings(&self) -> ReaderSettings {
        settings_read::read(&self.settings, |preferences| {
            ReaderSettings::read(
                |flag: Flag| match preferences.get(flag.entry().key) {
                    Some(Value::Boolean(on)) => *on,
                    _ => flag.default_value(),
                },
                |choice: Choice| match preferences.get(choice.entry().key) {
                    Some(Value::Integer(number)) => *number,
                    _ => choice.default_value(),
                },
            )
        })
    }

    fn store(&self, setting: Setting) {
        let (key, value) = match setting {
            Setting::Flag(flag, on) => (flag.entry().key, Value::Boolean(on)),
            Setting::Choice(choice, number) => (choice.entry().key, Value::Integer(number)),
        };
        settings_read::write_value(&self.settings, key, Some(value));
    }

    fn platform(&self) -> Platform {
        let sdk = Sdk::new(self.loaders.device().sdk);
        Platform {
            scoped_storage: sdk.scoped_storage(),
            announces_copy: sdk.announces_copy(),
        }
    }

    fn provide_image(&self, loader: PageLoader, index: usize) -> Work<Option<Uri>> {
        let directory = self.temp.clone();
        Box::pin(async move {
            let provided = tokio::task::spawn_blocking(move || {
                let directory = directory?;
                let name = loader.image_filename(index)?;
                std::fs::create_dir_all(&directory).ok()?;
                let path = directory.join(name);
                let mut file = File::create(&path).ok()?;
                let saved = loader.save(index, &mut file);
                saved
                    .then(|| url::Url::from_file_path(&path).ok())
                    .flatten()
            })
            .await;
            provided
                .ok()
                .flatten()
                .map(|address| Uri::new(address.as_str()))
        })
    }

    fn shown_document(&self, document: &Uri) -> String {
        self.locations.shown_document(document.as_str())
    }

    fn now(&self) -> i64 {
        self.clock.now_millis() / 1000
    }

    fn save_progress(&self, progress: ReadProgress) {
        let data = Arc::clone(&self.data);
        let visits = self.visits.clone();
        let page = i32::try_from(progress.page).unwrap_or(i32::MAX);
        drop(self.handle.spawn_blocking(move || {
            visits.wait();
            logged(
                "reading progress",
                data.put_read_page(progress.gallery_id, page),
            );
        }));
    }
}
