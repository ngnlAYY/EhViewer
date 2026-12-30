//! Bounded decoding of the GitHub update responses: the repository, the latest
//! release, workflow runs, workflow artifacts and a commit comparison.
//!
//! Every decoded text and collection is checked against a budget and the raw
//! JSON size is bounded. Failures carry a fixed message and never include the
//! body.
use serde::{Deserialize, Deserializer, de::DeserializeOwned};

use crate::Error;

/// Maximum UTF-8 bytes of one response's JSON.
pub const MAX_JSON: usize = 2 * 1024 * 1024;
/// Maximum items in one decoded collection.
pub const MAX_ITEMS: usize = 4096;
/// Maximum UTF-8 bytes in one decoded text.
pub const MAX_TEXT: usize = 65_536;
/// The error text of every rejected response.
pub const INVALID_RESPONSE: &str = "Invalid update response";

/// The latest release.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Release {
    /// The release's version tag.
    pub tag_name: String,
    /// The release notes; empty for a release without any.
    #[serde(deserialize_with = "null_as_empty")]
    pub body: String,
    /// The release page URL.
    pub html_url: String,
    /// The release binaries in server order.
    pub assets: Vec<Asset>,
}

/// One release binary.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Asset {
    /// The binary's file name.
    pub name: String,
    /// The download URL.
    pub url: String,
}

/// One workflow run.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct WorkflowRun {
    /// The full commit SHA.
    pub head_sha: String,
    /// Display title.
    pub display_title: String,
    /// The URL of the run's artifact list.
    pub artifacts_url: String,
}

/// One workflow artifact; whether it has expired is not read.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Artifact {
    /// The artifact name.
    pub name: String,
    /// The download URL.
    pub archive_download_url: String,
}

/// One commit of a comparison.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Commit {
    /// Commit detail.
    pub commit: CommitDetail,
}

/// Commit display facts.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct CommitDetail {
    /// Author display name.
    pub author: CommitAuthor,
    /// Full message.
    pub message: String,
}

/// Commit author fact.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct CommitAuthor {
    /// Display name, never an authentication identity.
    pub name: String,
}

/// The server sends `null` for a text nobody wrote.
fn null_as_empty<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Option::<String>::deserialize(deserializer).map(Option::unwrap_or_default)
}

#[derive(Deserialize)]
struct Repo {
    default_branch: String,
}

#[derive(Deserialize)]
struct Runs {
    workflow_runs: Vec<WorkflowRun>,
}

#[derive(Deserialize)]
struct Artifacts {
    artifacts: Vec<Artifact>,
}

#[derive(Deserialize)]
struct Comparison {
    commits: Vec<Commit>,
}

/// Decodes the repository's default branch.
///
/// # Errors
/// Returns [`Error::Other`] with [`INVALID_RESPONSE`] for malformed JSON,
/// missing fields or an over-budget value.
pub fn parse_repo(json: &str) -> Result<String, Error> {
    let repo: Repo = parse(json)?;
    text(&repo.default_branch)?;
    Ok(repo.default_branch)
}

/// Decodes the latest release.
///
/// # Errors
/// Returns [`Error::Other`] with [`INVALID_RESPONSE`] for malformed JSON,
/// missing fields or an over-budget value.
pub fn parse_release(json: &str) -> Result<Release, Error> {
    let release: Release = parse(json)?;
    count(release.assets.len())?;
    for value in [&release.tag_name, &release.body, &release.html_url]
        .into_iter()
        .chain(
            release
                .assets
                .iter()
                .flat_map(|asset| [&asset.name, &asset.url]),
        )
    {
        text(value)?;
    }
    Ok(release)
}

/// Decodes the workflow runs in server order.
///
/// # Errors
/// Returns [`Error::Other`] with [`INVALID_RESPONSE`] for malformed JSON,
/// missing fields or an over-budget value.
pub fn parse_workflow_runs(json: &str) -> Result<Vec<WorkflowRun>, Error> {
    let runs: Runs = parse(json)?;
    count(runs.workflow_runs.len())?;
    for run in &runs.workflow_runs {
        text(&run.head_sha)?;
        text(&run.display_title)?;
        text(&run.artifacts_url)?;
    }
    Ok(runs.workflow_runs)
}

/// Decodes the workflow artifacts in server order.
///
/// # Errors
/// Returns [`Error::Other`] with [`INVALID_RESPONSE`] for malformed JSON,
/// missing fields or an over-budget value.
pub fn parse_artifacts(json: &str) -> Result<Vec<Artifact>, Error> {
    let artifacts: Artifacts = parse(json)?;
    count(artifacts.artifacts.len())?;
    for artifact in &artifacts.artifacts {
        text(&artifact.name)?;
        text(&artifact.archive_download_url)?;
    }
    Ok(artifacts.artifacts)
}

/// Decodes the commits of a comparison.
///
/// # Errors
/// Returns [`Error::Other`] with [`INVALID_RESPONSE`] for malformed JSON,
/// missing fields or an over-budget value.
pub fn parse_comparison(json: &str) -> Result<Vec<Commit>, Error> {
    let comparison: Comparison = parse(json)?;
    count(comparison.commits.len())?;
    for commit in &comparison.commits {
        text(&commit.commit.message)?;
        text(&commit.commit.author.name)?;
    }
    Ok(comparison.commits)
}

fn parse<T: DeserializeOwned>(json: &str) -> Result<T, Error> {
    if json.len() > MAX_JSON {
        return Err(invalid());
    }
    // Going through `Value` keeps the last duplicate field, including ignored
    // ones. serde_json's recursion limit bounds depth; the raw byte budget
    // bounds allocation.
    let value: serde_json::Value = serde_json::from_str(json).map_err(|_| invalid())?;
    serde_json::from_value(value).map_err(|_| invalid())
}

fn text(value: &str) -> Result<(), Error> {
    if value.len() > MAX_TEXT {
        Err(invalid())
    } else {
        Ok(())
    }
}

fn count(size: usize) -> Result<(), Error> {
    if size > MAX_ITEMS {
        Err(invalid())
    } else {
        Ok(())
    }
}

fn invalid() -> Error {
    crate::error::invalid(INVALID_RESPONSE)
}

#[cfg(test)]
mod tests;
