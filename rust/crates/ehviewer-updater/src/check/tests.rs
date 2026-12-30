use std::sync::Mutex;

use ehviewer_preferences::shared::SharedPreferences;
use tempfile::TempDir;

use super::*;

const DAY: i64 = 86_400;
const NOW: Instant = Instant {
    seconds: 1_000 * DAY,
    nanos: 0,
};

/// Canned responses; a missing one is a failing status.
#[derive(Default)]
struct Fake {
    repository: Option<String>,
    workflow: Option<String>,
    artifacts: Option<String>,
    comparison: Option<String>,
    release: Option<String>,
    calls: Mutex<Vec<String>>,
}

impl Fake {
    fn answer(&self, call: &str, json: Option<&String>) -> Result<String, Error> {
        self.calls.lock().unwrap().push(call.to_owned());
        json.cloned().ok_or(Error::Status(500))
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl Responses for Fake {
    fn repository(&self) -> impl std::future::Future<Output = Result<String, Error>> {
        std::future::ready(self.answer("repository", self.repository.as_ref()))
    }

    fn workflow(&self, branch: &str) -> impl std::future::Future<Output = Result<String, Error>> {
        std::future::ready(self.answer(&format!("workflow {branch}"), self.workflow.as_ref()))
    }

    fn artifacts(&self, url: &str) -> impl std::future::Future<Output = Result<String, Error>> {
        std::future::ready(self.answer(&format!("artifacts {url}"), self.artifacts.as_ref()))
    }

    fn comparison(
        &self,
        current: &str,
        latest: &str,
    ) -> impl std::future::Future<Output = Result<String, Error>> {
        std::future::ready(self.answer(
            &format!("comparison {current}...{latest}"),
            self.comparison.as_ref(),
        ))
    }

    fn release(&self) -> impl std::future::Future<Output = Result<String, Error>> {
        std::future::ready(self.answer("release", self.release.as_ref()))
    }
}

fn installed() -> Installed {
    let mut installed = Installed::new("moe.example.app", "1.0.0");
    installed.commit_sha = "abc1234".into();
    installed.flavor = "release".into();
    installed.abis = vec!["arm64-v8a".into()];
    installed
}

fn settings(installed: &Installed, ci: bool, last: i64, interval: i32) -> (Settings, TempDir) {
    let directory = TempDir::new().unwrap();
    let settings = Settings::new(
        SharedPreferences::deferred(directory.path().join("preferences.pb")),
        installed,
    );
    settings.set_ci_channel(ci).unwrap();
    settings.set_last_update_time(last).unwrap();
    settings.set_interval_days(interval).unwrap();
    (settings, directory)
}

fn release_json(tag: &str) -> String {
    format!(
        r#"{{"tag_name":"{tag}","body":"Notes\nmore","html_url":"page","assets":[
            {{"name":"app-release-universal.apk","url":"https://dl/universal"}},
            {{"name":"app-release-arm64-v8a.apk","url":"https://dl/arm64"}}]}}"#
    )
}

fn run_json(sha: &str) -> String {
    format!(
        r#"{{"workflow_runs":[{{"head_sha":"{sha}","display_title":"Fix things","artifacts_url":"https://api/artifacts"}},
            {{"head_sha":"older","display_title":"Old","artifacts_url":"https://api/old"}}]}}"#
    )
}

const ARTIFACTS: &str = r#"{"artifacts":[
    {"name":"app-release-x86_64","archive_download_url":"https://dl/x86_64.zip"},
    {"name":"app-release-arm64-v8a","archive_download_url":"https://dl/arm64.zip"}]}"#;

const COMPARISON: &str = r#"{"commits":[
    {"commit":{"message":"First line\n\nBody","author":{"name":"alice"}}},
    {"commit":{"message":"Second","author":{"name":"bob"}}}]}"#;

fn ci_fake(sha: &str) -> Fake {
    Fake {
        repository: Some(r#"{"default_branch":"main"}"#.into()),
        workflow: Some(run_json(sha)),
        artifacts: Some(ARTIFACTS.into()),
        comparison: Some(COMPARISON.into()),
        ..Fake::default()
    }
}

async fn check(
    fake: &Fake,
    ci: bool,
    last: i64,
    interval: i32,
    force: bool,
) -> (Result<Option<Release>, Error>, Settings, TempDir) {
    let installed = installed();
    let (settings, directory) = settings(&installed, ci, last, interval);
    let result = run(fake, &settings, &installed, NOW, force).await;
    (result, settings, directory)
}

#[tokio::test]
async fn a_check_before_the_interval_ends_asks_nothing() {
    let fake = Fake::default();
    let (result, settings, _directory) = check(&fake, false, 995 * DAY, 7, false).await;
    assert!(result.unwrap().is_none());
    assert_eq!(fake.calls(), Vec::<String>::new());
    assert_eq!(settings.last_update_time().unwrap(), 995 * DAY);
}

#[tokio::test]
async fn an_interval_of_zero_never_checks_unless_forced() {
    let fake = Fake {
        release: Some(release_json("v2.0.0")),
        ..Fake::default()
    };
    let (result, ..) = check(&fake, false, 0, 0, false).await;
    assert!(result.unwrap().is_none());
    assert_eq!(fake.calls(), Vec::<String>::new());
    let (result, ..) = check(&fake, false, 0, 0, true).await;
    assert!(result.unwrap().is_some());
}

#[tokio::test]
async fn a_due_check_stores_its_time_before_it_asks() {
    let fake = Fake::default();
    let (result, settings, _directory) = check(&fake, false, 0, 7, false).await;
    assert!(matches!(result, Err(Error::Status(500))));
    assert_eq!(settings.last_update_time().unwrap(), NOW.seconds);
}

#[tokio::test]
async fn the_release_channel_offers_the_asset_of_the_abi() {
    let fake = Fake {
        release: Some(release_json("v2.0.0")),
        ..Fake::default()
    };
    let (result, ..) = check(&fake, false, 0, 7, false).await;
    assert_eq!(
        result.unwrap(),
        Some(Release {
            version: "v2.0.0".into(),
            changelog: "Notes\nmore".into(),
            download_link: "https://dl/arm64".into(),
        })
    );
    assert_eq!(fake.calls(), ["release"]);
}

#[tokio::test]
async fn the_installed_version_is_not_offered() {
    let fake = Fake {
        release: Some(release_json("1.0.0")),
        ..Fake::default()
    };
    let (result, ..) = check(&fake, false, 0, 7, false).await;
    assert!(result.unwrap().is_none());
}

#[tokio::test]
async fn a_release_without_assets_is_an_error_even_for_the_installed_version() {
    let fake = Fake {
        release: Some(r#"{"tag_name":"1.0.0","body":"","html_url":"","assets":[]}"#.into()),
        ..Fake::default()
    };
    let (result, ..) = check(&fake, false, 0, 7, false).await;
    assert!(matches!(result, Err(Error::Policy(_))));
    let fake = Fake {
        release: Some("not json".into()),
        ..Fake::default()
    };
    let (result, ..) = check(&fake, false, 0, 7, false).await;
    assert!(matches!(result, Err(Error::Response(_))));
}

#[tokio::test]
async fn the_ci_channel_offers_the_build_with_the_commit_lines() {
    let fake = ci_fake("fedcba9876");
    let (result, ..) = check(&fake, true, 0, 7, false).await;
    assert_eq!(
        result.unwrap(),
        Some(Release {
            version: "fedcba9".into(),
            changelog: "First line (@alice)\nSecond (@bob)".into(),
            download_link: "https://dl/arm64.zip".into(),
        })
    );
    assert_eq!(
        fake.calls(),
        [
            "repository",
            "workflow main",
            "artifacts https://api/artifacts",
            "comparison abc1234...fedcba9",
        ]
    );
}

#[tokio::test]
async fn the_installed_commit_is_not_offered() {
    let fake = ci_fake("abc1234ffff");
    let (result, ..) = check(&fake, true, 0, 7, false).await;
    assert!(result.unwrap().is_none());
    assert_eq!(fake.calls(), ["repository", "workflow main"]);
}

#[tokio::test]
async fn an_installed_commit_longer_than_seven_characters_is_compared_by_seven() {
    let mut installed = installed();
    installed.commit_sha = "abc1234ff".into();
    let (settings, _directory) = settings(&installed, true, 0, 7);
    let fake = ci_fake("abc1234ffff");
    let result = run(&fake, &settings, &installed, NOW, false).await;
    assert!(result.unwrap().is_none());
}

#[tokio::test]
async fn an_unreadable_comparison_leaves_the_title_of_the_run() {
    for comparison in [None, Some("not json".to_owned())] {
        let fake = Fake {
            comparison,
            ..ci_fake("fedcba9876")
        };
        let (result, ..) = check(&fake, true, 0, 7, false).await;
        assert_eq!(result.unwrap().unwrap().changelog, "Fix things");
    }
}

#[tokio::test]
async fn the_ci_channel_fails_on_each_missing_step() {
    let steps: [fn(&mut Fake); 5] = [
        |fake| fake.repository = None,
        |fake| fake.workflow = Some(r#"{"workflow_runs":[]}"#.into()),
        |fake| fake.artifacts = None,
        |fake| fake.artifacts = Some(r#"{"artifacts":[]}"#.into()),
        |fake| fake.workflow = Some("[]".into()),
    ];
    for step in steps {
        let mut fake = ci_fake("fedcba9876");
        step(&mut fake);
        let (result, ..) = check(&fake, true, 0, 7, false).await;
        assert!(result.is_err());
    }
}

#[test]
fn the_short_sha_is_seven_code_units() {
    assert_eq!(short_sha("0123456789"), "0123456");
    assert_eq!(short_sha("abc"), "abc");
    assert_eq!(short_sha("012345\u{1F600}"), "012345\u{FFFD}");
}

#[test]
fn a_commit_line_ends_at_the_first_line_of_the_message() {
    let commits = updater::parse_comparison(COMPARISON).unwrap();
    assert_eq!(commit_lines(&commits), "First line (@alice)\nSecond (@bob)");
    assert_eq!(commit_lines(&[]), "");
}
