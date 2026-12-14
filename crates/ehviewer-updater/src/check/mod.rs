//! The check for a newer release or build.
//!
//! A check is due after the configured interval or when forced; it stores its
//! time before it asks the server. The release channel reads the latest
//! release and compares its tag with the installed version name. The CI
//! channel reads the repository's default branch, its latest successful
//! workflow run and the run's artifacts, and compares the first seven
//! characters of the run's commit with the installed commit; the changelog is
//! the commit lines since the installed build, or the run's title when they
//! cannot be read.

use ehviewer_domain::update_policy::{self, Build, Comparison, Instant};
use ehviewer_net::updater::{self, Commit};

use crate::{Error, Installed, Release, Settings};

/// The responses of the update server, as text.
pub(crate) trait Responses {
    /// The repository.
    async fn repository(&self) -> Result<String, Error>;
    /// The latest successful push run of the CI workflow on `branch`.
    async fn workflow(&self, branch: &str) -> Result<String, Error>;
    /// The artifacts of the run at `url`.
    async fn artifacts(&self, url: &str) -> Result<String, Error>;
    /// The commits from `current` to `latest`.
    async fn comparison(&self, current: &str, latest: &str) -> Result<String, Error>;
    /// The latest release.
    async fn release(&self) -> Result<String, Error>;
}

/// Runs a check at `now`; `None` when none is due or the installed build is
/// the latest.
pub(crate) async fn run(
    responses: &impl Responses,
    settings: &Settings,
    installed: &Installed,
    now: Instant,
    force: bool,
) -> Result<Option<Release>, Error> {
    if !update_policy::check_due(
        now,
        settings.last_update_time()?,
        settings.interval_days()?,
        force,
    )? {
        return Ok(None);
    }
    settings.set_last_update_time(now.seconds)?;
    let build = Build {
        flavor: &installed.flavor,
        abis: &installed.abis,
    };
    if settings.ci_channel()? {
        ci_build(responses, installed, &build).await
    } else {
        release(responses, installed, &build).await
    }
}

async fn ci_build(
    responses: &impl Responses,
    installed: &Installed,
    build: &Build<'_, String>,
) -> Result<Option<Release>, Error> {
    let branch = updater::parse_repo(&responses.repository().await?)?;
    let runs = updater::parse_workflow_runs(&responses.workflow(&branch).await?)?;
    let run = &runs[update_policy::select_workflow(runs.len())?];
    if update_policy::compare_workflow(&installed.commit_sha, &run.head_sha) == Comparison::NoUpdate
    {
        return Ok(None);
    }
    let version = short_sha(&run.head_sha);
    let artifacts = updater::parse_artifacts(&responses.artifacts(&run.artifacts_url).await?)?;
    let names: Vec<&str> = artifacts
        .iter()
        .map(|artifact| artifact.name.as_str())
        .collect();
    let artifact = &artifacts[update_policy::select_artifact(&names, build)?];
    let lines = match responses.comparison(&installed.commit_sha, &version).await {
        Ok(json) => updater::parse_comparison(&json)
            .ok()
            .map(|commits| commit_lines(&commits)),
        Err(_) => None,
    };
    let changelog = lines.unwrap_or_else(|| run.display_title.clone());
    Ok(Some(Release {
        version,
        changelog,
        download_link: artifact.archive_download_url.clone(),
    }))
}

async fn release(
    responses: &impl Responses,
    installed: &Installed,
    build: &Build<'_, String>,
) -> Result<Option<Release>, Error> {
    let release = updater::parse_release(&responses.release().await?)?;
    let names: Vec<&str> = release
        .assets
        .iter()
        .map(|asset| asset.name.as_str())
        .collect();
    let asset = &release.assets[update_policy::select_release(&names, build)?];
    if update_policy::compare_release(&installed.version_name, &release.tag_name)
        == Comparison::NoUpdate
    {
        return Ok(None);
    }
    Ok(Some(Release {
        version: release.tag_name,
        changelog: release.body,
        download_link: asset.url.clone(),
    }))
}

/// The first seven UTF-16 code units of `sha`; a unit cut from a surrogate
/// pair becomes U+FFFD.
fn short_sha(sha: &str) -> String {
    let units: Vec<u16> = sha.encode_utf16().take(7).collect();
    String::from_utf16_lossy(&units)
}

/// One line per commit: the first line of its message and its author.
fn commit_lines(commits: &[Commit]) -> String {
    commits
        .iter()
        .map(|commit| {
            let message = commit.commit.message.split('\n').next().unwrap_or_default();
            format!("{message} (@{})", commit.commit.author.name)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests;
