//! The crates `[patch.crates-io]` replaces must be built from their patched copies.
//!
//! A version requirement that leaves a patch behind makes Cargo take the
//! published crate and only warn.

use std::fs;
use std::path::Path;

pub fn run(root: &Path) -> Result<(), String> {
    let read = |name: &str| {
        let path = root.join(name);
        fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))
    };
    let manifest = read("Cargo.toml")?;
    check(&patched(&manifest), &read("Cargo.lock")?)
}

/// The names the manifest's `[patch.crates-io]` table replaces.
fn patched(manifest: &str) -> Vec<&str> {
    manifest
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "[patch.crates-io]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('=').map(|(name, _)| name.trim()))
        .collect()
}

/// A path package is one the lock file records without a `source`.
fn check(patched: &[&str], lock: &str) -> Result<(), String> {
    for name in patched {
        let line = format!("name = \"{name}\"");
        let mut packages = lock
            .split("[[")
            .filter_map(|block| block.strip_prefix("package]]"))
            .filter(|block| block.lines().any(|found| found == line))
            .peekable();
        if packages.peek().is_none() {
            return Err(format!("patched crate {name} is not in Cargo.lock"));
        }
        if packages.any(|block| block.lines().any(|found| found.starts_with("source = "))) {
            return Err(format!(
                "patched crate {name} comes from a registry in Cargo.lock; see rust/vendor/README.md"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{self, Json};
    use crate::support::{TempDir, repo_root};

    const MANIFEST: &str = "[workspace]\nmembers = []\n\n[patch.crates-io]\n# why\n\
                            zip = { path = \"vendor/zip\" }\n\n[profile.dev]\ndebug = 1\n";
    const PATH_LOCK: &str = "# lock\n[[package]]\nname = \"zip\"\nversion = \"1.0.0\"\n";
    const REGISTRY: &str = "\n[[package]]\nname = \"zip\"\nversion = \"1.0.1\"\n\
                            source = \"registry+https://r.test\"\n";

    #[test]
    fn reads_only_the_names_of_the_patch_table() {
        assert_eq!(patched(MANIFEST), ["zip"]);
    }

    #[test]
    fn requires_every_patched_crate_as_a_path_package_only() {
        check(&["zip"], PATH_LOCK).unwrap();
        assert!(check(&["zip"], "").is_err());
        assert!(check(&["zip"], REGISTRY).is_err());
        assert!(check(&["zip"], &format!("{PATH_LOCK}{REGISTRY}")).is_err());
    }

    #[test]
    fn checks_the_workspace_below_the_root() {
        let dir = TempDir::new("xtask-patches-").unwrap();
        assert!(run(dir.path()).is_err());
        fs::write(dir.path().join("Cargo.toml"), MANIFEST).unwrap();
        fs::write(dir.path().join("Cargo.lock"), PATH_LOCK).unwrap();
        run(dir.path()).unwrap();
    }

    #[test]
    fn the_update_bot_leaves_every_patched_crate_alone() {
        let root = repo_root().unwrap();
        let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
        let config = fs::read_to_string(root.join(".github/renovate.json")).unwrap();
        let config = json::parse(&config).unwrap();
        let disabled: Vec<&str> = config
            .get("packageRules")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .filter(|rule| rule.get("enabled") == Some(&Json::Bool(false)))
            .filter_map(|rule| rule.get("matchDepNames").and_then(Json::as_array))
            .flatten()
            .filter_map(Json::as_str)
            .collect();
        let names = patched(&manifest);
        assert!(!names.is_empty());
        for name in names {
            assert!(disabled.contains(&name), "{name} is open to updates");
        }
    }
}
