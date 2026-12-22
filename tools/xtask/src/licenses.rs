//! Application license list exporter and checker.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::json::{self, Json};
use crate::support::run_checked;

const OUTPUT_REL: &str = "rust/apps/ehviewer/licenses.tsv";
const PACKAGE: &str = "ehviewer";
const TARGET: &str = "aarch64-linux-android";

pub fn run(root: &Path, check_only: bool) -> Result<(), String> {
    let mut cmd = Command::new("cargo");
    cmd.current_dir(root).args([
        "metadata",
        "--format-version=1",
        "--locked",
        "--filter-platform",
        TARGET,
    ]);
    let metadata = json::parse(&stdout(&mut cmd, "cargo metadata")?)?;
    let mut tree = Command::new("cargo");
    tree.current_dir(root).args([
        "tree", "--locked", "-p", PACKAGE, "-e", "normal", "--target", TARGET, "--prefix", "none",
        "-f", "{p}",
    ]);
    let rows = shipped(
        libraries(&metadata, PACKAGE, root)?,
        &stdout(&mut tree, "cargo tree")?,
    )?;
    let text = render(&rows);
    let out_path = root.join(OUTPUT_REL);
    if check_only {
        let existing = fs::read_to_string(&out_path)
            .map_err(|e| format!("cannot read {}: {e}", out_path.display()))?;
        if existing != text {
            return Err(format!("{OUTPUT_REL} is stale; run cargo xtask licenses"));
        }
        println!("Licenses check passed ({} libraries)", rows.len());
        return Ok(());
    }
    fs::write(&out_path, text).map_err(|e| format!("cannot write {}: {e}", out_path.display()))?;
    println!("Wrote {} ({} libraries)", OUTPUT_REL, rows.len());
    Ok(())
}

fn stdout(command: &mut Command, what: &str) -> Result<String, String> {
    let output = run_checked(command, what)?;
    String::from_utf8(output.stdout).map_err(|e| format!("{what} output is not UTF-8: {e}"))
}

pub type LicenseRow = (String, String, String, String);

pub fn libraries(
    metadata: &Json,
    root_package: &str,
    workspace: &Path,
) -> Result<Vec<LicenseRow>, String> {
    let pkg_array = metadata
        .get("packages")
        .and_then(Json::as_array)
        .ok_or_else(|| "metadata missing packages array".to_owned())?;
    let mut packages: HashMap<&str, &Json> = HashMap::with_capacity(pkg_array.len());
    let mut start: Option<&str> = None;
    for pkg in pkg_array {
        let id = pkg
            .get("id")
            .and_then(Json::as_str)
            .ok_or_else(|| "package missing id".to_owned())?;
        let name = pkg
            .get("name")
            .and_then(Json::as_str)
            .ok_or_else(|| "package missing name".to_owned())?;
        packages.insert(id, pkg);
        if name == root_package && start.is_none() {
            start = Some(id);
        }
    }
    let start = start.ok_or_else(|| format!("root package {root_package:?} not found"))?;

    let node_array = metadata
        .get("resolve")
        .and_then(|r| r.get("nodes"))
        .and_then(Json::as_array)
        .ok_or_else(|| "metadata missing resolve.nodes".to_owned())?;
    let mut nodes: HashMap<&str, &Json> = HashMap::with_capacity(node_array.len());
    for node in node_array {
        let id = node
            .get("id")
            .and_then(Json::as_str)
            .ok_or_else(|| "resolve node missing id".to_owned())?;
        nodes.insert(id, node);
    }

    let mut seen = BTreeSet::new();
    seen.insert(start);
    let mut pending = vec![start];
    while let Some(current) = pending.pop() {
        let node = nodes
            .get(current)
            .ok_or_else(|| format!("missing resolve node {current}"))?;
        let deps = node
            .get("deps")
            .and_then(Json::as_array)
            .ok_or_else(|| format!("node {current} missing deps"))?;
        for dep in deps {
            let dep_kinds = dep
                .get("dep_kinds")
                .and_then(Json::as_array)
                .ok_or_else(|| "dependency missing dep_kinds".to_owned())?;
            let normal = dep_kinds
                .iter()
                .any(|kind| matches!(kind.get("kind"), Some(Json::Null)));
            if !normal {
                continue;
            }
            let pkg_id = dep
                .get("pkg")
                .and_then(Json::as_str)
                .ok_or_else(|| "dependency missing pkg".to_owned())?;
            if seen.insert(pkg_id) {
                pending.push(pkg_id);
            }
        }
    }

    let crates_dir = workspace.join("rust/crates");
    let apps_dir = workspace.join("rust/apps");
    let mut rows = Vec::new();
    for id in seen {
        let pkg = packages
            .get(id)
            .ok_or_else(|| format!("missing package {id}"))?;
        let manifest_str = pkg
            .get("manifest_path")
            .and_then(Json::as_str)
            .ok_or_else(|| format!("package {id} missing manifest_path"))?;
        let manifest = Path::new(manifest_str);
        if manifest.starts_with(&crates_dir) || manifest.starts_with(&apps_dir) {
            continue;
        }
        let name = pkg
            .get("name")
            .and_then(Json::as_str)
            .ok_or_else(|| format!("package {id} missing name"))?
            .to_owned();
        let version = pkg
            .get("version")
            .and_then(Json::as_str)
            .ok_or_else(|| format!("package {id} missing version"))?
            .to_owned();
        let license = pkg
            .get("license")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned();
        let homepage = pkg.get("homepage").and_then(Json::as_str).unwrap_or("");
        let repository = pkg.get("repository").and_then(Json::as_str).unwrap_or("");
        let site = if !homepage.is_empty() {
            homepage
        } else {
            repository
        }
        .to_owned();
        rows.push((name, version, license, site));
    }
    rows.sort_by(|a, b| (a.0.to_lowercase(), &a.1).cmp(&(b.0.to_lowercase(), &b.1)));
    Ok(rows)
}

/// The rows whose package `tree` lists, one `name vVERSION` per line as
/// `cargo tree --prefix none -f {p}` prints them.
///
/// `cargo metadata` also resolves optional dependencies that only a weak
/// feature names, which are not built.
pub fn shipped(rows: Vec<LicenseRow>, tree: &str) -> Result<Vec<LicenseRow>, String> {
    let mut built = BTreeSet::new();
    for line in tree.lines().filter(|line| !line.is_empty()) {
        let mut words = line.split_whitespace();
        let package = words
            .next()
            .zip(words.next().and_then(|word| word.strip_prefix('v')));
        built.insert(package.ok_or_else(|| format!("unexpected cargo tree line {line:?}"))?);
    }
    Ok(rows
        .into_iter()
        .filter(|(name, version, ..)| built.contains(&(name.as_str(), version.as_str())))
        .collect())
}

pub fn render(rows: &[LicenseRow]) -> String {
    let mut out = String::new();
    for (name, version, license, site) in rows {
        out.push_str(name);
        out.push('\t');
        out.push_str(version);
        out.push('\t');
        out.push_str(license);
        out.push('\t');
        out.push_str(site);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_metadata() -> Json {
        json::parse(
            r#"{
  "packages": [
    {"id": "ehviewer 0.1.0", "name": "ehviewer", "version": "0.1.0", "manifest_path": "/work/rust/apps/ehviewer/Cargo.toml", "license": null, "homepage": null, "repository": null},
    {"id": "ehviewer-net 0.1.0", "name": "ehviewer-net", "version": "0.1.0", "manifest_path": "/work/rust/crates/ehviewer-net/Cargo.toml", "license": null, "homepage": null, "repository": null},
    {"id": "Zeta 2.0.0", "name": "Zeta", "version": "2.0.0", "manifest_path": "/reg/zeta/Cargo.toml", "license": "MIT", "homepage": null, "repository": "https://z.test"},
    {"id": "alpha 1.0.0", "name": "alpha", "version": "1.0.0", "manifest_path": "/reg/alpha/Cargo.toml", "license": "MIT OR Apache-2.0", "homepage": "https://a.test", "repository": "https://r.test"},
    {"id": "alpha 0.9.0", "name": "alpha", "version": "0.9.0", "manifest_path": "/reg/alpha09/Cargo.toml", "license": null, "homepage": null, "repository": null},
    {"id": "vendored 1.0.0", "name": "vendored", "version": "1.0.0", "manifest_path": "/work/rust/vendor/vendored/Cargo.toml", "license": "Zlib", "homepage": null, "repository": null},
    {"id": "build-only 1.0.0", "name": "build-only", "version": "1.0.0", "manifest_path": "/reg/build/Cargo.toml", "license": "MIT", "homepage": null, "repository": null},
    {"id": "test-only 1.0.0", "name": "test-only", "version": "1.0.0", "manifest_path": "/reg/test/Cargo.toml", "license": "MIT", "homepage": null, "repository": null}
  ],
  "resolve": {
    "nodes": [
      {"id": "ehviewer 0.1.0", "deps": [
        {"pkg": "ehviewer-net 0.1.0", "dep_kinds": [{"kind": null}]},
        {"pkg": "Zeta 2.0.0", "dep_kinds": [{"kind": null}, {"kind": "build"}]},
        {"pkg": "alpha 1.0.0", "dep_kinds": [{"kind": null}]},
        {"pkg": "build-only 1.0.0", "dep_kinds": [{"kind": "build"}]},
        {"pkg": "test-only 1.0.0", "dep_kinds": [{"kind": "dev"}]}
      ]},
      {"id": "ehviewer-net 0.1.0", "deps": [
        {"pkg": "alpha 0.9.0", "dep_kinds": [{"kind": null}]},
        {"pkg": "vendored 1.0.0", "dep_kinds": [{"kind": null}]}
      ]},
      {"id": "Zeta 2.0.0", "deps": [{"pkg": "alpha 1.0.0", "dep_kinds": [{"kind": null}]}]},
      {"id": "alpha 1.0.0", "deps": []},
      {"id": "alpha 0.9.0", "deps": []},
      {"id": "vendored 1.0.0", "deps": []},
      {"id": "build-only 1.0.0", "deps": []},
      {"id": "test-only 1.0.0", "deps": []}
    ]
  }
}"#,
        )
        .expect("valid sample metadata")
    }

    #[test]
    fn lists_the_normal_dependencies_outside_the_workspace_crates() {
        let rows = libraries(&sample_metadata(), "ehviewer", Path::new("/work")).unwrap();
        assert_eq!(
            rows,
            vec![
                (
                    "alpha".to_owned(),
                    "0.9.0".to_owned(),
                    String::new(),
                    String::new()
                ),
                (
                    "alpha".to_owned(),
                    "1.0.0".to_owned(),
                    "MIT OR Apache-2.0".to_owned(),
                    "https://a.test".to_owned()
                ),
                (
                    "vendored".to_owned(),
                    "1.0.0".to_owned(),
                    "Zlib".to_owned(),
                    String::new()
                ),
                (
                    "Zeta".to_owned(),
                    "2.0.0".to_owned(),
                    "MIT".to_owned(),
                    "https://z.test".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn keeps_only_the_libraries_the_dependency_tree_builds() {
        let rows = libraries(&sample_metadata(), "ehviewer", Path::new("/work")).unwrap();
        let tree = "ehviewer v0.1.0 (/work/rust/apps/ehviewer)\n\
                    alpha v1.0.0\n\
                    Zeta v2.0.0 (proc-macro)\n\
                    vendored v1.0.0 (/work/rust/vendor/vendored)\n\
                    alpha v1.0.0 (*)\n";
        let kept: Vec<_> = shipped(rows, tree)
            .unwrap()
            .into_iter()
            .map(|(name, version, ..)| format!("{name} {version}"))
            .collect();
        assert_eq!(kept, ["alpha 1.0.0", "vendored 1.0.0", "Zeta 2.0.0"]);
    }

    #[test]
    fn rejects_a_dependency_tree_line_without_a_version() {
        assert!(shipped(Vec::new(), "alpha 1.0.0\n").is_err());
    }

    #[test]
    fn renders_one_tab_separated_line_per_library() {
        let rows = vec![
            (
                "a".to_owned(),
                "1".to_owned(),
                "MIT".to_owned(),
                "https://a.test".to_owned(),
            ),
            ("b".to_owned(), "2".to_owned(), String::new(), String::new()),
        ];
        assert_eq!(render(&rows), "a\t1\tMIT\thttps://a.test\nb\t2\t\t\n");
    }
}
