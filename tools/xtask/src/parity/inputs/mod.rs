//! The pinned third-party inputs of the parity lanes
//! (`tools/parity/inputs.json`) and `cargo xtask parity fetch`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::json::{self, Json};
use crate::sha256::sha256_hex;
use crate::support::{gradle_cache_root, run_checked};

/// The manifest, relative to the repository root.
const MANIFEST: &str = "tools/parity/inputs.json";

/// Where inputs outside the Gradle cache are stored, relative to the root.
const DOWNLOADS: &str = "build/parity-inputs";

/// One file of the manifest.
pub struct Input {
    pub name: String,
    pub version: String,
    pub sha256: String,
    pub url: String,
    /// The path below the Gradle module cache, for Maven artifacts.
    pub cache: Option<String>,
    /// The digest of an AAR's `classes.jar`.
    pub classes_sha256: Option<String>,
}

impl Input {
    /// Where the lanes read the file.
    pub fn path(&self, root: &Path) -> Result<PathBuf, String> {
        if let Some(cache) = &self.cache {
            return Ok(gradle_cache_root()?.join(cache));
        }
        let file = self
            .url
            .rsplit('/')
            .next()
            .filter(|file| !file.is_empty())
            .ok_or_else(|| format!("{}: URL names no file", self.name))?;
        Ok(root.join(DOWNLOADS).join(file))
    }
}

pub fn load(root: &Path) -> Result<Vec<Input>, String> {
    let path = root.join(MANIFEST);
    let text =
        fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let document = json::parse_unique(&text)?;
    let files = document
        .get("files")
        .and_then(Json::as_array)
        .ok_or_else(|| format!("{MANIFEST}: missing files array"))?;
    files.iter().map(entry).collect()
}

fn entry(value: &Json) -> Result<Input, String> {
    let optional = |key: &str| value.get(key).and_then(Json::as_str).map(str::to_owned);
    let required = |key: &str| optional(key).ok_or_else(|| format!("{MANIFEST}: missing {key}"));
    Ok(Input {
        name: required("name")?,
        version: required("version")?,
        sha256: required("sha256")?,
        url: required("url")?,
        cache: optional("cache"),
        classes_sha256: optional("classes_sha256"),
    })
}

/// The input of that name and its file, whose digest matches the pin.
pub fn verified(root: &Path, name: &str) -> Result<(Input, PathBuf), String> {
    let input = load(root)?
        .into_iter()
        .find(|input| input.name == name)
        .ok_or_else(|| format!("{MANIFEST} has no input {name}"))?;
    let path = input.path(root)?;
    if !path.is_file() {
        return Err(format!(
            "missing pinned artifact {name} {}; run `cargo xtask parity fetch`",
            input.version
        ));
    }
    check(&input, &path)?;
    Ok((input, path))
}

fn check(input: &Input, path: &Path) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if sha256_hex(&bytes) != input.sha256 {
        return Err(format!(
            "artifact drift: {} is not the pinned {} {}",
            path.display(),
            input.name,
            input.version
        ));
    }
    Ok(())
}

/// Downloads every input that is absent. A file already in place is only
/// checked, so a drifted one fails instead of being replaced.
pub fn fetch(root: &Path) -> Result<(), String> {
    let inputs = load(root)?;
    let mut fetched = 0usize;
    for input in &inputs {
        let path = input.path(root)?;
        if path.is_file() {
            check(input, &path)?;
        } else {
            install(input, &path, &download)?;
            fetched += 1;
        }
    }
    println!(
        "{} pinned inputs present, {fetched} downloaded",
        inputs.len()
    );
    Ok(())
}

/// Puts the file in place only once its digest matches.
fn install(
    input: &Input,
    path: &Path,
    download: &dyn Fn(&str, &Path) -> Result<(), String>,
) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("{} has no parent", path.display()))?;
    fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    let part = path.with_extension("part");
    let result = download(&input.url, &part)
        .and_then(|()| check(input, &part))
        .and_then(|()| {
            fs::rename(&part, path).map_err(|e| format!("cannot write {}: {e}", path.display()))
        });
    if result.is_err() {
        // Nothing unverified stays behind; the file may not exist at all.
        let _ = fs::remove_file(&part);
    }
    result
}

fn download(url: &str, destination: &Path) -> Result<(), String> {
    println!("downloading {url}");
    let mut curl = Command::new("curl");
    curl.args([
        "--disable",
        "--fail",
        "--silent",
        "--show-error",
        "--location",
    ])
    .args(["--proto", "=https", "--proto-redir", "=https"])
    .args(["--retry", "3", "--max-time", "600", "--output"])
    .arg(destination)
    .arg(url);
    run_checked(&mut curl, "curl")?;
    Ok(())
}

#[cfg(test)]
mod tests;
