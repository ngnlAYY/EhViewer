//! The reader screen's side of the host over the services.

use std::fs::File;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use ehviewer_data::Data;
use ehviewer_data::clock::Clock;
use ehviewer_domain::reader_navigation::gallery_entry;
use ehviewer_download::Manager;
use ehviewer_effects::port::Effects;
use ehviewer_effects::request::Uri;
use ehviewer_effects::sdk::Sdk;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_reader::archive::{ArchiveFile, Opening, PasswordPrompt};
use ehviewer_reader::loader::{PageLoader, ReadProgress};
use ehviewer_screens::env::{Archive, Failure, Locked, Opened, Platform, Readers, Work};
use ehviewer_screens::reader::{Choice, Flag, ReaderSettings, Setting};
use ehviewer_spider::Gallery;
use tokio::runtime::Handle;

use crate::services::Loaders;

use super::blocking::offload;
use super::failure::failure;

mod downloaded;
#[cfg(test)]
mod tests;

/// The reader's loaders, settings and progress over the services.
pub(super) struct Viewers {
    pub data: Arc<Data>,
    pub downloads: Arc<Manager>,
    pub loaders: Loaders,
    pub settings: SharedPreferences,
    pub effects: Arc<dyn Effects>,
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
                let mut prompt = prompt.lock().unwrap_or_else(PoisonError::into_inner);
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
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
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

impl Readers for Viewers {
    fn open_gallery(
        &self,
        gallery_id: i64,
        _token: String,
        page: i32,
    ) -> Work<Result<Opened, Failure>> {
        let data = Arc::clone(&self.data);
        let loaders = self.loaders.clone();
        let downloads = Arc::clone(&self.downloads);
        let temp = self.temp.clone();
        Box::pin(async move {
            let gallery = data
                .cached_detail(gallery_id)
                .map(|page| page.detail.gallery_info)
                .or_else(|| data.listed(gallery_id))
                .or_else(|| {
                    downloads
                        .library()
                        .item(gallery_id)
                        .map(|item| item.summary())
                })
                .ok_or_else(|| Failure::new("the gallery is not known"))?;
            let entry = gallery_entry(page, false);
            let (start, downloaded) = {
                let data = Arc::clone(&data);
                let downloads = Arc::clone(&downloads);
                let loaders = loaders.clone();
                let gallery = gallery.clone();
                let temp = temp;
                offload(move || {
                    let start = if entry.reads_progress {
                        data.read_page(gallery_id).unwrap_or_else(|error| {
                            log::error!("reading progress: {error}");
                            0
                        })
                    } else {
                        page
                    };
                    let start = usize::try_from(start).unwrap_or(0);
                    let held =
                        downloaded::archive_of(downloads.library(), &gallery, temp.as_deref())
                            .map_err(failure)?;
                    let loader = if let Some((file, name)) = held {
                        match loaders
                            .downloaded(file, name, &gallery, start)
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
                let name = source.rsplit('/').next().unwrap_or(&source).to_owned();
                let archive = ArchiveFile {
                    file,
                    name,
                    gallery: None,
                };
                let saved = downloaded::saved_passwords(&settings);
                match loaders.archive(archive, &saved).map_err(failure)? {
                    Opening::Ready(opened) => Ok(Archive::Ready(opened.loader)),
                    Opening::PasswordRequired(prompt) => Ok(Archive::Locked(Arc::new(Unlock {
                        prompt: Arc::new(Mutex::new(Some(prompt))),
                        settings,
                    }))),
                }
            })
            .await
            .map_err(failure)?
        })
    }

    fn settings(&self) -> ReaderSettings {
        let read = |preferences: &ehviewer_preferences::preferences::Preferences| {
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
        };
        super::settings_read::read_with(&self.settings, read)
            .unwrap_or_else(|| ReaderSettings::read(Flag::default_value, Choice::default_value))
    }

    fn store(&self, setting: Setting) {
        let (key, value) = match setting {
            Setting::Flag(flag, on) => (flag.entry().key, Value::Boolean(on)),
            Setting::Choice(choice, number) => (choice.entry().key, Value::Integer(number)),
        };
        if let Err(error) = self.settings.change(|preferences| {
            preferences.set(key.to_owned(), value);
        }) {
            log::error!("setting {key}: {error}");
        }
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

    fn now(&self) -> i64 {
        self.clock.now_millis() / 1000
    }

    fn save_progress(&self, progress: ReadProgress) {
        let data = Arc::clone(&self.data);
        let page = i32::try_from(progress.page).unwrap_or(i32::MAX);
        drop(self.handle.spawn_blocking(move || {
            if let Err(error) = data.put_read_page(progress.gallery_id, page) {
                log::error!("reading progress: {error}");
            }
        }));
    }
}
