//! Application license list and notices exporter and checker.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::json::{self, Json};
use crate::notices;
use crate::support::run_checked;

const LIST_REL: &str = "rust/apps/ehviewer/licenses.tsv";
/// The resources the APK packages under `META-INF/licenses/`.
const RESOURCES_REL: &str = "client/android/src/main/resources/META-INF/licenses";
/// The application's own texts, each with the name of its copy in the APK.
const OWN_TEXTS: [(&str, &str); 2] = [
    ("LICENSE", "ehviewer-LICENSE.txt"),
    ("NOTICE", "ehviewer-NOTICE.txt"),
];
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
        "tree",
        "--locked",
        "-p",
        PACKAGE,
        "-e",
        "normal,no-proc-macro",
        "--target",
        TARGET,
        "--prefix",
        "none",
        "-f",
        "{p}",
    ]);
    let linked = shipped(
        libraries(&metadata, PACKAGE, root)?,
        &stdout(&mut tree, "cargo tree")?,
    )?;
    let mut outputs = vec![
        (LIST_REL.to_owned(), render(&linked)),
        (
            format!("{RESOURCES_REL}/THIRD_PARTY_NOTICES.txt"),
            notices::render(&linked)?,
        ),
    ];
    for (source, copy) in OWN_TEXTS {
        let path = root.join(source);
        let text = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        outputs.push((format!("{RESOURCES_REL}/{copy}"), text));
    }
    publish(root, &outputs, check_only)?;
    let verdict = if check_only {
        "check passed"
    } else {
        "written"
    };
    println!("Licenses {verdict} ({} libraries)", linked.len());
    Ok(())
}

/// Writes each output below `root`, or with `check_only` compares it.
fn publish(root: &Path, outputs: &[(String, String)], check_only: bool) -> Result<(), String> {
    for (relative, text) in outputs {
        let path = root.join(relative);
        if check_only {
            let existing = fs::read_to_string(&path)
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            if existing != *text {
                return Err(format!("{relative} is stale; run cargo xtask licenses"));
            }
        } else {
            fs::write(&path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        }
    }
    Ok(())
}

fn stdout(command: &mut Command, what: &str) -> Result<String, String> {
    let output = run_checked(command, what)?;
    String::from_utf8(output.stdout).map_err(|e| format!("{what} output is not UTF-8: {e}"))
}

/// A crate outside the workspace's own that the application links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    pub name: String,
    pub version: String,
    /// The SPDX expression its manifest declares, empty without one.
    pub license: String,
    /// Its home page, or else its repository.
    pub site: String,
    pub repository: String,
    /// The directory of its package.
    pub directory: PathBuf,
}

pub fn libraries(
    metadata: &Json,
    root_package: &str,
    workspace: &Path,
) -> Result<Vec<Library>, String> {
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
        rows.push(Library {
            name,
            version,
            license,
            site,
            repository: repository.to_owned(),
            directory: manifest.parent().unwrap_or(manifest).to_path_buf(),
        });
    }
    rows.sort_by(|a, b| {
        (a.name.to_lowercase(), &a.version).cmp(&(b.name.to_lowercase(), &b.version))
    });
    Ok(rows)
}

/// The rows whose package `tree` lists, one `name vVERSION` per line as
/// `cargo tree --prefix none -f {p}` prints them.
///
/// `cargo metadata` also resolves optional dependencies that only a weak
/// feature names, which are not built.
pub fn shipped(rows: Vec<Library>, tree: &str) -> Result<Vec<Library>, String> {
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
        .filter(|library| built.contains(&(library.name.as_str(), library.version.as_str())))
        .collect())
}

pub fn render(rows: &[Library]) -> String {
    let mut out = String::new();
    for library in rows {
        out.push_str(&library.name);
        out.push('\t');
        out.push_str(&library.version);
        out.push('\t');
        out.push_str(&library.license);
        out.push('\t');
        out.push_str(&library.site);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::TempDir;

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

    fn library(name: &str, version: &str, license: &str, site: &str) -> Library {
        Library {
            name: name.to_owned(),
            version: version.to_owned(),
            license: license.to_owned(),
            site: site.to_owned(),
            repository: String::new(),
            directory: PathBuf::new(),
        }
    }

    #[test]
    fn lists_the_normal_dependencies_outside_the_workspace_crates() {
        let rows = libraries(&sample_metadata(), "ehviewer", Path::new("/work")).unwrap();
        let listed: Vec<_> = rows
            .iter()
            .map(|row| {
                (
                    row.name.as_str(),
                    row.version.as_str(),
                    row.license.as_str(),
                    row.site.as_str(),
                )
            })
            .collect();
        assert_eq!(
            listed,
            [
                ("alpha", "0.9.0", "", ""),
                ("alpha", "1.0.0", "MIT OR Apache-2.0", "https://a.test"),
                ("vendored", "1.0.0", "Zlib", ""),
                ("Zeta", "2.0.0", "MIT", "https://z.test"),
            ]
        );
        assert_eq!(rows[1].repository, "https://r.test");
        assert_eq!(rows[1].directory, Path::new("/reg/alpha"));
    }

    #[test]
    fn keeps_only_the_libraries_the_dependency_tree_builds() {
        let rows = libraries(&sample_metadata(), "ehviewer", Path::new("/work")).unwrap();
        let tree = "ehviewer v0.1.0 (/work/rust/apps/ehviewer)\n\
                    alpha v1.0.0\n\
                    Zeta v2.0.0\n\
                    vendored v1.0.0 (/work/rust/vendor/vendored)\n\
                    alpha v1.0.0 (*)\n";
        let kept: Vec<_> = shipped(rows, tree)
            .unwrap()
            .into_iter()
            .map(|library| format!("{} {}", library.name, library.version))
            .collect();
        assert_eq!(kept, ["alpha 1.0.0", "vendored 1.0.0", "Zeta 2.0.0"]);
    }

    #[test]
    fn rejects_a_dependency_tree_line_without_a_version() {
        assert!(shipped(Vec::new(), "alpha 1.0.0\n").is_err());
    }

    #[test]
    fn renders_one_tab_separated_line_per_library() {
        let rows = [
            library("a", "1", "MIT", "https://a.test"),
            library("b", "2", "", ""),
        ];
        assert_eq!(render(&rows), "a\t1\tMIT\thttps://a.test\nb\t2\t\t\n");
    }

    #[test]
    fn writes_the_outputs_and_then_accepts_them() {
        let dir = TempDir::new("xtask-licenses-").unwrap();
        let outputs = [("list".to_owned(), "a\n".to_owned())];
        assert!(publish(dir.path(), &outputs, true).is_err());
        publish(dir.path(), &outputs, false).unwrap();
        publish(dir.path(), &outputs, true).unwrap();
        let changed = [("list".to_owned(), "b\n".to_owned())];
        let error = publish(dir.path(), &changed, true).unwrap_err();
        assert_eq!(error, "list is stale; run cargo xtask licenses");
        let nowhere = [("missing/list".to_owned(), String::new())];
        assert!(publish(dir.path(), &nowhere, false).is_err());
    }
}
