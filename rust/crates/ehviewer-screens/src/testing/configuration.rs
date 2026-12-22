//! The settings screens' side of the host over memory.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use ehviewer_domain::settings::catalog::{Default, Setting};
use ehviewer_effects::request::Uri;
use ehviewer_locks::Locked;

use crate::env::{Backup, Build, Cleared, Configuration, Failure, FavoritesPage, Offer, Work};

/// What the screens asked of the host, in order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Call {
    Flag(&'static str, bool),
    Number(&'static str, i32),
    SignOut,
    ClearIgneous,
    Site(i32),
    News(bool, i32),
    CrashLog(bool),
    ClearHistory,
    DumpLog(Uri),
    Export(Uri),
    Import(Uri),
    BackupDatabase,
    CheckUpdate(bool),
    Download(Offer),
    Install,
    UseTree(Uri),
    UseAppDirectory,
    ReleasePermissions,
    UseDefaultDirectory,
    Load(bool),
    Store,
}

enum Stored {
    Flag(bool),
    Number(i32),
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "one flag per scripted account or platform fact"
)]
struct Inner {
    values: HashMap<&'static str, Stored>,
    calls: Vec<Call>,
    failing: HashSet<&'static str>,
    signed_in: bool,
    igneous: bool,
    translatable: bool,
    old_platform: bool,
    software_bitmaps: bool,
    cleared: Cleared,
    offer: Option<Offer>,
    pages: VecDeque<FavoritesPage>,
    revision: u64,
    notify: Option<fn()>,
}

/// The stored settings and the account in memory; an operation named with
/// [`fail`](Self::fail) answers with a failure.
pub(crate) struct ScriptedConfiguration(Arc<Mutex<Inner>>);

impl std::default::Default for ScriptedConfiguration {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Inner {
            values: HashMap::new(),
            calls: Vec::new(),
            failing: HashSet::new(),
            signed_in: false,
            igneous: false,
            translatable: false,
            old_platform: false,
            software_bitmaps: false,
            cleared: Cleared {
                kept: false,
                at_default: false,
            },
            offer: None,
            pages: VecDeque::new(),
            revision: 0,
            notify: None,
        })))
    }
}

pub(crate) fn offer() -> Offer {
    Offer {
        version: "1.2.3".to_owned(),
        changelog: "Fixes".to_owned(),
        link: "https://updates.test/app.apk".to_owned(),
    }
}

pub(crate) fn page(count: i32, counts: Vec<i32>, has_next: bool) -> FavoritesPage {
    FavoritesPage {
        count,
        counts,
        has_next,
    }
}

impl ScriptedConfiguration {
    pub(crate) fn build_info() -> Build {
        Build {
            repository: "owner/name".to_owned(),
            version_name: "1.0".to_owned(),
            commit_sha: "abc".to_owned(),
            commit_time: "then".to_owned(),
        }
    }

    pub(crate) fn calls(&self) -> Vec<Call> {
        self.0.locked().calls.clone()
    }

    pub(crate) fn sign_in(&self, igneous: bool) {
        let mut inner = self.0.locked();
        inner.signed_in = true;
        inner.igneous = igneous;
    }

    pub(crate) fn translatable(&self) {
        self.0.locked().translatable = true;
    }

    pub(crate) fn old_platform(&self) {
        self.0.locked().old_platform = true;
    }

    pub(crate) fn no_hardware_bitmaps(&self) {
        self.0.locked().software_bitmaps = true;
    }

    pub(crate) fn clear_result(&self, kept: bool, at_default: bool) {
        self.0.locked().cleared = Cleared { kept, at_default };
    }

    pub(crate) fn offer_release(&self) {
        self.0.locked().offer = Some(offer());
    }

    pub(crate) fn push_page(&self, page: FavoritesPage) {
        self.0.locked().pages.push_back(page);
    }

    /// Makes the operation `name` fail from now on.
    pub(crate) fn fail(&self, name: &'static str) {
        self.0.locked().failing.insert(name);
    }

    pub(crate) fn put_flag(&self, setting: Setting, value: bool) {
        self.put(setting, Stored::Flag(value));
    }

    pub(crate) fn put_number(&self, setting: Setting, value: i32) {
        self.put(setting, Stored::Number(value));
    }

    fn put(&self, setting: Setting, value: Stored) {
        let notify = {
            let mut inner = self.0.locked();
            inner.values.insert(setting.key, value);
            inner.revision += 1;
            inner.notify
        };
        if let Some(notify) = notify {
            notify();
        }
    }

    fn record(&self, call: Call) {
        self.0.locked().calls.push(call);
    }

    fn outcome(&self, call: Call, name: &'static str) -> Result<(), Failure> {
        let mut inner = self.0.locked();
        inner.calls.push(call);
        if inner.failing.contains(name) {
            Err(Failure::new(name))
        } else {
            Ok(())
        }
    }

    fn work(&self, call: Call, name: &'static str) -> Work<Result<(), Failure>> {
        let result = self.outcome(call, name);
        Box::pin(async move { result })
    }
}

struct ScriptedBackup(Arc<Mutex<Inner>>);

impl Backup for ScriptedBackup {
    fn load(&self, next: bool) -> Work<Result<FavoritesPage, Failure>> {
        let mut inner = self.0.locked();
        inner.calls.push(Call::Load(next));
        let result = if inner.failing.contains("load") {
            Err(Failure::new("load"))
        } else {
            inner
                .pages
                .pop_front()
                .ok_or_else(|| Failure::new("no page"))
        };
        Box::pin(async move { result })
    }

    fn store(&self) -> Work<Result<(), Failure>> {
        let mut inner = self.0.locked();
        inner.calls.push(Call::Store);
        let result = if inner.failing.contains("store") {
            Err(Failure::new("store"))
        } else {
            Ok(())
        };
        Box::pin(async move { result })
    }
}

impl Configuration for ScriptedConfiguration {
    fn flag(&self, setting: Setting) -> bool {
        match self.0.locked().values.get(setting.key) {
            Some(Stored::Flag(value)) => *value,
            _ => matches!(setting.default, Default::Boolean(true)),
        }
    }

    fn number(&self, setting: Setting) -> i32 {
        match self.0.locked().values.get(setting.key) {
            Some(Stored::Number(value)) => *value,
            _ => match setting.default {
                Default::Integer(value) => value,
                _ => 0,
            },
        }
    }

    fn text(&self, setting: Setting) -> Option<String> {
        (setting.key == "display_name").then(|| "Name".to_owned())
    }

    fn revision(&self) -> u64 {
        self.0.locked().revision
    }

    fn on_change(&self, notify: fn()) {
        self.0.locked().notify.get_or_insert(notify);
    }

    fn set_flag(&self, setting: Setting, value: bool) -> Result<(), Failure> {
        let result = self.outcome(Call::Flag(setting.key, value), "set");
        if result.is_ok() {
            self.put_flag(setting, value);
        }
        result
    }

    fn set_number(&self, setting: Setting, value: i32) -> Result<(), Failure> {
        let result = self.outcome(Call::Number(setting.key, value), "set");
        if result.is_ok() {
            self.put_number(setting, value);
        }
        result
    }

    fn signed_in(&self) -> bool {
        self.0.locked().signed_in
    }

    fn identity_cookies(&self) -> Vec<(String, String)> {
        vec![("ipb_member_id".to_owned(), "1".to_owned())]
    }

    fn has_igneous(&self) -> bool {
        self.0.locked().igneous
    }

    fn sign_out(&self) -> Work<Result<(), Failure>> {
        self.work(Call::SignOut, "sign_out")
    }

    fn clear_igneous(&self) {
        self.record(Call::ClearIgneous);
    }

    fn favorite_names(&self) -> Vec<String> {
        (0..10).map(|slot| format!("Favorites {slot}")).collect()
    }

    fn set_gallery_site(&self, site: i32) -> Work<Result<(), Failure>> {
        self.work(Call::Site(site), "site")
    }

    fn request_news(&self, enabled: bool, second_of_day: i32) -> Result<(), Failure> {
        self.outcome(Call::News(enabled, second_of_day), "news")
    }

    fn set_save_crash_log(&self, enabled: bool) -> Result<(), Failure> {
        self.outcome(Call::CrashLog(enabled), "crash_log")
    }

    fn clear_search_history(&self) -> Work<Result<(), Failure>> {
        self.work(Call::ClearHistory, "clear_history")
    }

    fn tags_translatable(&self) -> bool {
        self.0.locked().translatable
    }

    fn languages(&self) -> Vec<String> {
        vec!["en-US".to_owned(), "ja".to_owned()]
    }

    fn file_stamp(&self) -> String {
        "stamp".to_owned()
    }

    fn dump_log(&self, document: Uri) -> Work<Result<(), Failure>> {
        self.work(Call::DumpLog(document), "dump_log")
    }

    fn export_database(&self, document: Uri) -> Work<Result<(), Failure>> {
        self.work(Call::Export(document), "export")
    }

    fn import_database(&self, document: Uri) -> Work<Result<(), Failure>> {
        self.work(Call::Import(document), "import")
    }

    fn favorites_backup(&self) -> Box<dyn Backup> {
        Box::new(ScriptedBackup(Arc::clone(&self.0)))
    }

    fn build(&self) -> Build {
        Self::build_info()
    }

    fn check_update(&self, force: bool) -> Work<Result<Option<Offer>, Failure>> {
        let result = self
            .outcome(Call::CheckUpdate(force), "check")
            .map(|()| self.0.locked().offer.clone());
        Box::pin(async move { result })
    }

    fn backup_database(&self) -> Work<Result<(), Failure>> {
        self.work(Call::BackupDatabase, "backup_database")
    }

    fn download_update(&self, offer: Offer) -> Work<Result<(), Failure>> {
        self.work(Call::Download(offer), "download")
    }

    fn install_update(&self) -> Work<Result<(), Failure>> {
        self.work(Call::Install, "install")
    }

    fn resumed(&self) {}

    fn download_location_valid(&self) -> Work<bool> {
        Box::pin(async { true })
    }

    fn shown_location(&self) -> String {
        "/downloads".to_owned()
    }

    fn clear_default_directory(&self) -> Cleared {
        self.0.locked().cleared
    }

    fn old_platform(&self) -> bool {
        self.0.locked().old_platform
    }

    fn hardware_bitmaps(&self) -> bool {
        !self.0.locked().software_bitmaps
    }

    fn use_tree(&self, tree: Uri) -> Work<Result<(), Failure>> {
        self.work(Call::UseTree(tree), "tree")
    }

    fn use_app_directory(&self) -> Work<Result<(), Failure>> {
        self.work(Call::UseAppDirectory, "app_directory")
    }

    fn release_permissions(&self) {
        self.record(Call::ReleasePermissions);
    }

    fn use_default_directory(&self) -> Work<()> {
        self.record(Call::UseDefaultDirectory);
        Box::pin(async {})
    }
}
