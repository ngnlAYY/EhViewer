//! The settings screens' side of the host over the services.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use ehviewer_data::Data;
use ehviewer_data::clock::{Clock, format_file_time, format_posted};
use ehviewer_data::search_history::SearchHistory;
use ehviewer_data::session::SessionController;
use ehviewer_domain::catalog_state::Navigation;
use ehviewer_domain::contracts::GalleryFavoritesPage;
use ehviewer_domain::settings::catalog::{self, Default as Fallback, Setting};
use ehviewer_effects::request::Uri;
use ehviewer_http::CookieJar;
use ehviewer_i18n::Locale;
use ehviewer_net::cookie::store::{CLEAR_IGNEOUS, site_cookies};
use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::{
    Backup, Build, Cleared, Configuration, Failure, FavoritesPage, Offer, Work,
};
use ehviewer_updater::{Release, Updater};
use url::Url;

use crate::services::changes::Changes;
use crate::services::{Layout, Locations, TagDatabase, Target};

const E_HENTAI: &str = "https://e-hentai.org";
const EX_HENTAI: &str = "https://exhentai.org";
const CI_CHANNEL: &str = catalog::CI_UPDATE_CHANNEL.key;
/// The first API level with the document picker for trees.
const SDK_DOCUMENT_TREES: u32 = 29;
const GITHUB: &str = "https://github.com/";

/// The services the settings screens use.
pub(super) struct Configured {
    pub settings: SharedPreferences,
    pub changes: Changes,
    pub data: Arc<Data>,
    pub session: Arc<SessionController>,
    pub jar: Arc<dyn CookieJar>,
    pub clock: Arc<dyn Clock>,
    pub updater: Arc<Updater>,
    pub layout: Layout,
    pub tags: Arc<TagDatabase>,
    pub history: Option<Arc<SearchHistory>>,
    pub default_downloads: PathBuf,
    pub sdk: u32,
    pub locations: Arc<dyn Locations>,
}

fn failure(error: impl std::fmt::Display) -> Failure {
    Failure::new(error.to_string())
}

fn unavailable(what: &str) -> Work<Result<(), Failure>> {
    let failed = failure(format!("{what} is not available in this build"));
    Box::pin(async move { Err(failed) })
}

impl Configured {
    fn stored<T>(&self, pick: impl FnOnce(&Preferences) -> Option<T>) -> Option<T> {
        self.settings
            .read()
            .ok()
            .and_then(|preferences| pick(&preferences))
    }

    fn write(&self, edit: impl FnOnce(&mut Preferences)) -> Result<(), Failure> {
        self.settings.change(edit).map(drop).map_err(failure)
    }

    fn target(&self) -> Option<Target> {
        self.settings.read().ok().and_then(|preferences| {
            Target::from_preferences(&preferences, &self.default_downloads).ok()
        })
    }

    fn cookies(&self, site: &str) -> ehviewer_net::cookie::store::SiteCookies {
        let stored = Url::parse(site).ok().and_then(|url| self.jar.stored(&url));
        site_cookies(stored.as_deref())
    }

    fn location(&self, chosen: std::io::Result<Target>) -> Result<(), Failure> {
        let target = chosen.map_err(failure)?;
        self.write(|preferences| target.store(preferences))
    }
}

impl Configuration for Configured {
    fn flag(&self, setting: Setting) -> bool {
        if setting.key == CI_CHANNEL {
            return self.updater.settings().ci_channel().unwrap_or(false);
        }
        self.stored(|preferences| match preferences.get(setting.key) {
            Some(Value::Boolean(value)) => Some(*value),
            _ => None,
        })
        .unwrap_or(matches!(setting.default, Fallback::Boolean(true)))
    }

    fn number(&self, setting: Setting) -> i32 {
        self.stored(|preferences| match preferences.get(setting.key) {
            Some(Value::Integer(value)) => Some(*value),
            _ => None,
        })
        .unwrap_or(match setting.default {
            Fallback::Integer(value) => value,
            _ => 0,
        })
    }

    fn text(&self, setting: Setting) -> Option<String> {
        self.stored(|preferences| match preferences.get(setting.key) {
            Some(Value::String(value)) => Some(value.clone()),
            _ => None,
        })
    }

    fn set_flag(&self, setting: Setting, value: bool) -> Result<(), Failure> {
        if setting.key == CI_CHANNEL {
            return self
                .updater
                .settings()
                .set_ci_channel(value)
                .map_err(failure);
        }
        self.write(|preferences| preferences.set(setting.key.to_owned(), Value::Boolean(value)))
    }

    fn set_number(&self, setting: Setting, value: i32) -> Result<(), Failure> {
        self.write(|preferences| preferences.set(setting.key.to_owned(), Value::Integer(value)))
    }

    fn signed_in(&self) -> bool {
        self.session
            .store()
            .snapshot()
            .is_ok_and(|snapshot| snapshot.has_auth_cookies)
    }

    fn identity_cookies(&self) -> Vec<(String, String)> {
        let public = self.cookies(E_HENTAI);
        let restricted = self.cookies(EX_HENTAI);
        [
            ("ipb_member_id", public.member_id),
            ("ipb_pass_hash", public.pass_hash),
            ("igneous", restricted.igneous),
        ]
        .into_iter()
        .filter_map(|(name, value)| Some((name.to_owned(), value?)))
        .collect()
    }

    fn has_igneous(&self) -> bool {
        self.cookies(EX_HENTAI).igneous.is_some()
    }

    fn sign_out(&self) -> Work<Result<(), Failure>> {
        let session = Arc::clone(&self.session);
        Box::pin(async move { session.sign_out().await.map_err(failure) })
    }

    fn clear_igneous(&self) {
        if let Ok(url) = Url::parse(EX_HENTAI) {
            self.jar.store(&url, CLEAR_IGNEOUS);
        }
    }

    fn favorite_names(&self) -> Vec<String> {
        self.data
            .settings()
            .favorite_categories()
            .unwrap_or_default()
    }

    fn set_gallery_site(&self, site: i32) -> Work<Result<(), Failure>> {
        let site = if site == 1 {
            GallerySite::ExHentai
        } else {
            GallerySite::Public
        };
        let changes = self.changes.clone();
        Box::pin(async move { changes.set_gallery_site(site).await.map_err(failure) })
    }

    fn request_news(&self, enabled: bool, second_of_day: i32) -> Result<(), Failure> {
        self.changes
            .request_news(enabled, second_of_day)
            .map_err(failure)
    }

    fn set_save_crash_log(&self, enabled: bool) -> Result<(), Failure> {
        self.changes.set_save_crash_log(enabled).map_err(failure)
    }

    fn clear_search_history(&self) -> Work<Result<(), Failure>> {
        let history = self.history.clone();
        Box::pin(async move {
            match history {
                Some(history) => history.clear().map_err(failure),
                None => Err(failure("the search history is not available")),
            }
        })
    }

    fn tags_translatable(&self) -> bool {
        self.tags.initialized()
    }

    fn languages(&self) -> Vec<String> {
        Locale::ALL
            .iter()
            .map(|locale| locale.tag().to_owned())
            .collect()
    }

    fn file_stamp(&self) -> String {
        format_file_time(&*self.clock, self.clock.now_millis())
    }

    fn dump_log(&self, _document: Uri) -> Work<Result<(), Failure>> {
        unavailable("writing the logs")
    }

    fn export_database(&self, _document: Uri) -> Work<Result<(), Failure>> {
        unavailable("exporting the database")
    }

    fn import_database(&self, _document: Uri) -> Work<Result<(), Failure>> {
        unavailable("importing a database")
    }

    fn favorites_backup(&self) -> Box<dyn Backup> {
        Box::new(Favorites {
            data: Arc::clone(&self.data),
            loaded: Arc::default(),
        })
    }

    fn build(&self) -> Build {
        let installed = self.updater.installed();
        let repository = env!("CARGO_PKG_REPOSITORY");
        Build {
            repository: repository
                .strip_prefix(GITHUB)
                .unwrap_or(repository)
                .to_owned(),
            version_name: installed.version_name.clone(),
            commit_sha: installed.commit_sha.clone(),
            commit_time: format_posted(&*self.clock, installed.commit_time),
        }
    }

    fn check_update(&self, force: bool) -> Work<Result<Option<Offer>, Failure>> {
        let updater = Arc::clone(&self.updater);
        Box::pin(async move {
            let release = updater.check(force).await.map_err(failure)?;
            Ok(release.map(|release| Offer {
                version: release.version,
                changelog: release.changelog,
                link: release.download_link,
            }))
        })
    }

    fn backup_database(&self) -> Work<Result<(), Failure>> {
        unavailable("exporting the database")
    }

    fn download_update(&self, offer: Offer) -> Work<Result<(), Failure>> {
        let updater = Arc::clone(&self.updater);
        let target = self.layout.update_package.clone();
        Box::pin(async move {
            let release = Release {
                version: offer.version,
                changelog: offer.changelog,
                download_link: offer.link,
            };
            updater
                .download(&release, &target, |_| {})
                .await
                .map_err(failure)
        })
    }

    fn install_update(&self) -> Work<Result<(), Failure>> {
        unavailable("installing a package")
    }

    fn shown_location(&self) -> String {
        match self.target() {
            Some(Target::Directory(path)) => path.display().to_string(),
            Some(Target::Tree(uri)) => uri,
            None => String::new(),
        }
    }

    fn clear_default_directory(&self) -> Cleared {
        let default = &self.default_downloads;
        Cleared {
            kept: default.is_dir() && fs::remove_dir(default).is_err(),
            at_default: self.target() == Some(Target::Directory(default.clone())),
        }
    }

    fn old_platform(&self) -> bool {
        self.sdk < SDK_DOCUMENT_TREES
    }

    fn use_tree(&self, tree: Uri) -> Work<Result<(), Failure>> {
        let chosen = self.locations.choose_tree(tree.as_str());
        let stored = self.location(chosen);
        Box::pin(async move { stored })
    }

    fn use_app_directory(&self) -> Work<Result<(), Failure>> {
        let chosen = self.locations.choose_directory(&self.default_downloads);
        let stored = self.location(chosen);
        Box::pin(async move { stored })
    }

    fn release_permissions(&self) {
        if let Err(error) = self.locations.release_trees() {
            log::warn!("releasing the document permissions: {error}");
        }
    }

    fn use_default_directory(&self) {
        if let Err(error) = self.write(Target::reset) {
            log::error!("resetting the download location: {error}");
        }
    }
}

#[cfg(test)]
mod tests;

/// One backup of the cloud favorites.
struct Favorites {
    data: Arc<Data>,
    loaded: Arc<Mutex<Option<GalleryFavoritesPage>>>,
}

impl Backup for Favorites {
    fn load(&self, next: bool) -> Work<Result<FavoritesPage, Failure>> {
        let (data, loaded) = (Arc::clone(&self.data), Arc::clone(&self.loaded));
        Box::pin(async move {
            let cursor = if next {
                loaded
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .as_ref()
                    .and_then(|page| page.page.next.clone())
            } else {
                None
            };
            let navigation = Navigation {
                next: cursor,
                ..Navigation::default()
            };
            let url = data.favorites_url(-1, None, &navigation).map_err(failure)?;
            let page = data.cloud_favorites(&url).await.map_err(failure)?;
            let summary = FavoritesPage {
                count: i32::try_from(page.page.items.len()).unwrap_or(i32::MAX),
                counts: page.counts.clone(),
                has_next: page.page.next.is_some(),
            };
            *loaded.lock().unwrap_or_else(PoisonError::into_inner) = Some(page);
            Ok(summary)
        })
    }

    fn store(&self) -> Work<Result<(), Failure>> {
        let (data, loaded) = (Arc::clone(&self.data), Arc::clone(&self.loaded));
        Box::pin(async move {
            let galleries = loaded
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
                .map(|page| page.page.items.clone())
                .ok_or_else(|| failure("no page was loaded"))?;
            data.add_local_favorites(&galleries).map_err(failure)
        })
    }
}
