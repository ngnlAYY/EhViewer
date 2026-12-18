//! The settings screens' side of the host over the services.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use ehviewer_data::Data;
use ehviewer_data::clock::{Clock, format_file_time, format_posted};
use ehviewer_data::search_history::SearchHistory;
use ehviewer_data::session::SessionController;
use ehviewer_domain::catalog_state::Navigation;
use ehviewer_domain::contracts::GalleryFavoritesPage;
use ehviewer_domain::settings::catalog::{self, Default as Fallback, Setting};
use ehviewer_download::{Location, Manager};
use ehviewer_effects::port::{Effects, Error as EffectError};
use ehviewer_effects::request::{Request, Uri};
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
use tokio::sync::watch;
use url::Url;

use crate::services::changes::Changes;
use crate::services::crash::Info;
use crate::services::{Layout, Locations, Moving, SystemLog, TagDatabase, Target};
use ehviewer_storage::writer::Platform;

use super::blocking::{offload, try_blocking};
use super::failure::failure;

mod database;
mod logs;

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
    pub moving: Arc<Moving>,
    pub effects: Arc<dyn Effects>,
    pub downloads: Arc<Manager>,
    pub system_log: Option<Arc<dyn SystemLog>>,
    pub info: Info,
    pub database_platform: Platform,
    /// Counts the times the activity resumed.
    pub resumes: watch::Sender<u64>,
}

/// Applies a chosen download location, updating settings and moving state.
fn apply_location(
    locations: &dyn Locations,
    settings: &SharedPreferences,
    moving: &Moving,
    library: &ehviewer_download::Library,
    chosen: std::io::Result<Target>,
) -> Result<(), Failure> {
    let target = chosen.map_err(failure)?;
    let reached = locations.reach(&target).map_err(failure)?;
    settings
        .change(|preferences| target.store(preferences))
        .map(drop)
        .map_err(failure)?;
    moving.move_to(reached);
    if let Err(error) = library.import_existing_downloads() {
        log::warn!("Download import failed: {error}");
    }
    Ok(())
}

impl Configured {
    fn stored<T>(&self, pick: impl FnOnce(&Preferences) -> Option<T>) -> Option<T> {
        super::settings_read::read_option(&self.settings, pick)
    }

    fn write(&self, edit: impl FnOnce(&mut Preferences)) -> Result<(), Failure> {
        self.settings.change(edit).map(drop).map_err(failure)
    }

    fn target(&self) -> Option<Target> {
        self.stored(|preferences| {
            Target::from_preferences(preferences, &self.default_downloads).ok()
        })
    }

    fn cookies(&self, site: &str) -> ehviewer_net::cookie::store::SiteCookies {
        let stored = Url::parse(site).ok().and_then(|url| self.jar.stored(&url));
        site_cookies(stored.as_deref())
    }

    /// The directory the download location holds, to write a file into.
    fn download_root(&self) -> io::Result<Arc<dyn ehviewer_spider::Directory>> {
        self.moving.root()?.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "the download location is not a directory",
            )
        })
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
        try_blocking(move || match history {
            Some(history) => history.clear().map_err(failure),
            None => Err(Failure::new("the search history is not available")),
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

    fn dump_log(&self, document: Uri) -> Work<Result<(), Failure>> {
        let effects = Arc::clone(&self.effects);
        let (layout, info, system) = (
            self.layout.clone(),
            self.info.clone(),
            self.system_log.clone(),
        );
        let stamp = self.file_stamp();
        try_blocking(move || {
            let sink = effects.open_for_write(&document).map_err(failure)?;
            let directories: Vec<&std::path::Path> = [&layout.parse_error, &layout.crash]
                .into_iter()
                .filter_map(|directory| directory.as_deref())
                .collect();
            logs::dump(sink, &directories, &stamp, &info, system.as_deref()).map_err(failure)
        })
    }

    fn export_database(&self, document: Uri) -> Work<Result<(), Failure>> {
        let (effects, library) = (
            Arc::clone(&self.effects),
            Arc::clone(self.downloads.library()),
        );
        try_blocking(move || database::export(&*effects, &library, &document))
    }

    fn import_database(&self, document: Uri) -> Work<Result<(), Failure>> {
        let (effects, library) = (
            Arc::clone(&self.effects),
            Arc::clone(self.downloads.library()),
        );
        let (scratch, platform) = (
            self.layout.database.with_file_name(database::SCRATCH),
            self.database_platform.clone(),
        );
        try_blocking(move || database::import(&*effects, &library, &document, &scratch, &platform))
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
        let library = Arc::clone(self.downloads.library());
        let root = self.download_root().map_err(failure);
        let name = format!("{}.db", self.file_stamp());
        try_blocking(move || database::backup(&library, &*root?, &name))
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
        let package = self.layout.update_package.clone();
        let mut resumes = self.resumes.subscribe();
        let effects = Arc::clone(&self.effects);
        let checked = self.updater.install(&package, self.sdk).map_err(failure);
        Box::pin(async move {
            checked?;
            match effects.perform(Request::InstallPackage(package.clone())) {
                Ok(_) => return Ok(()),
                Err(EffectError::Denied) => {}
                Err(error) => return Err(failure(error)),
            }
            // The settings screen that allows installs opened: the install
            // goes on when the user comes back having allowed it.
            resumes.changed().await.map_err(failure)?;
            if !effects.may_install_packages() {
                return Err(Failure::new("installing packages is not allowed"));
            }
            effects
                .perform(Request::InstallPackage(package))
                .map(|_| ())
                .map_err(failure)
        })
    }

    fn resumed(&self) {
        self.resumes.send_modify(|count| *count += 1);
    }

    fn download_location_valid(&self) -> Work<bool> {
        let moving = Arc::clone(&self.moving);
        Box::pin(async move {
            tokio::task::spawn_blocking(move || moving.root().is_ok_and(|root| root.is_some()))
                .await
                .unwrap_or(false)
        })
    }

    fn shown_location(&self) -> String {
        match self.target() {
            Some(target) => self.locations.shown(&target),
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
        let locations = Arc::clone(&self.locations);
        let settings = self.settings.clone();
        let moving = Arc::clone(&self.moving);
        let library = Arc::clone(self.downloads.library());
        try_blocking(move || {
            let chosen = locations.choose_tree(tree.as_str());
            apply_location(&*locations, &settings, &moving, &library, chosen)
        })
    }

    fn use_app_directory(&self) -> Work<Result<(), Failure>> {
        let locations = Arc::clone(&self.locations);
        let settings = self.settings.clone();
        let moving = Arc::clone(&self.moving);
        let library = Arc::clone(self.downloads.library());
        let default_downloads = self.default_downloads.clone();
        try_blocking(move || {
            let chosen = locations.choose_directory(&default_downloads);
            apply_location(&*locations, &settings, &moving, &library, chosen)
        })
    }

    fn release_permissions(&self) {
        if let Err(error) = self.locations.release_trees() {
            log::warn!("releasing the document permissions: {error}");
        }
    }

    fn use_default_directory(&self) {
        if let Err(error) = self.write(Target::reset) {
            log::error!("resetting the download location: {error}");
            return;
        }
        match self
            .locations
            .reach(&Target::Directory(self.default_downloads.clone()))
        {
            Ok(location) => {
                self.moving.move_to(location);
                if let Err(error) = self.downloads.library().import_existing_downloads() {
                    log::warn!("Download import failed: {error}");
                }
            }
            Err(error) => log::error!("reaching the default download location: {error}"),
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
                .ok_or_else(|| Failure::new("no page was loaded"))?;
            offload(move || data.add_local_favorites(&galleries).map_err(failure)).await
        })
    }
}
