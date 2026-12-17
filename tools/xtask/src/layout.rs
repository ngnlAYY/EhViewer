//! Fail-closed source layout gate (1:1 port of `check_source_layout.py`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::support::{relative_posix, walk_files};

pub const BASELINE_REL: &str = "tools/baselines/source-layout.baseline";
pub const DIR_BASELINE_REL: &str = "tools/baselines/dir-density.baseline";

pub const ROOT_ALLOWLIST: &[&str] = &[
    ".cargo",
    ".editorconfig",
    ".github",
    ".gitignore",
    ".java-version",
    "Cargo.lock",
    "Cargo.toml",
    "LICENSE",
    "NOTICE",
    "README.md",
    "build.gradle.kts",
    "client",
    "docs",
    "gradle",
    "gradle.properties",
    "gradlew",
    "gradlew.bat",
    "rust",
    "rust-toolchain.toml",
    "rustfmt.toml",
    "settings.gradle.kts",
    "tools",
];

const PACKAGE_DIRECTORIES: &[&str] = &["rust/apps", "rust/crates"];
const DENSITY_ROOTS: &[&str] = &["rust/apps", "rust/crates", "client"];
const GENERIC_NAMES: &[&str] = &["common", "helpers", "misc", "shared", "util", "utils"];
const EXCLUDED_DIR_PARTS: &[&str] = &["target", "build", "tests", "benches", "test", "androidTest"];
const FILE_LIMIT: usize = 600;
const MOD_LIMIT: usize = 500;
const DIR_FILE_LIMIT: usize = 16;

pub fn run(root: &Path) -> Result<(), String> {
    let problems = check(root, None, None, None)?;
    for problem in &problems {
        eprintln!("{problem}");
    }
    if !problems.is_empty() {
        return Err(format!(
            "Source layout failed with {} violation(s)",
            problems.len()
        ));
    }
    println!("Source layout passed");
    Ok(())
}

pub fn check(
    root: &Path,
    baseline: Option<&BTreeMap<String, usize>>,
    dir_baseline: Option<&BTreeMap<String, usize>>,
    tracked_roots: Option<&BTreeSet<String>>,
) -> Result<Vec<String>, String> {
    let owned_baseline;
    let baseline = match baseline {
        Some(b) => b,
        None => {
            owned_baseline = load_baseline(&root.join(BASELINE_REL))?;
            &owned_baseline
        }
    };

    let owned_dir_baseline;
    let dir_baseline = match dir_baseline {
        Some(b) => b,
        None => {
            let default_path = root.join(DIR_BASELINE_REL);
            owned_dir_baseline = if default_path.is_file() {
                load_baseline(&default_path)?
            } else {
                BTreeMap::new()
            };
            &owned_dir_baseline
        }
    };

    let mut problems = Vec::new();
    let allowlist: BTreeSet<&str> = ROOT_ALLOWLIST.iter().copied().collect();

    let owned_roots;
    let roots = match tracked_roots {
        Some(r) => Some(r),
        None => {
            owned_roots = tracked_root_entries(root)?;
            owned_roots.as_ref()
        }
    };
    if let Some(roots) = roots {
        for entry in roots {
            if !allowlist.contains(entry.as_str()) {
                problems.push(format!("{entry}: unexpected tracked root entry"));
            }
        }
    }

    let members = packages(root)?;
    if members.is_empty() {
        problems.push("no workspace packages under rust/apps/ or rust/crates/".to_owned());
    }

    let mut used = BTreeSet::new();
    for package in &members {
        let name = relative_posix(package, root)?;
        let manifest = package.join("Cargo.toml");
        if !manifest.is_file() {
            problems.push(format!("{name}: missing Cargo.toml"));
        } else {
            let text = fs::read_to_string(&manifest)
                .map_err(|e| format!("cannot read {}: {e}", manifest.display()))?;
            if !has_workspace_lints(&text) {
                problems.push(format!(
                    "{name}: Cargo.toml must inherit [lints] workspace = true"
                ));
            }
        }
        if !package.join("README.md").is_file() {
            problems.push(format!("{name}: missing README.md"));
        }

        let source = package.join("src");
        if source.is_dir() {
            let mut root_files: Vec<PathBuf> = fs::read_dir(&source)
                .map_err(|e| format!("cannot read {}: {e}", source.display()))?
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "rs"))
                .collect();
            root_files.sort();
            for path in root_files {
                let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if file_name != "lib.rs" && file_name != "main.rs" {
                    let rel = relative_posix(&path, root)?;
                    problems.push(format!("{rel}: crate root holds only lib.rs/main.rs"));
                }
            }
        }

        let mut pkg_files = Vec::new();
        walk_files(package, &mut pkg_files)?;
        for path in pkg_files {
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let relative = relative_posix(&path, root)?;
            let text = fs::read_to_string(&path)
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            if has_path_attribute(&text) {
                problems.push(format!("{relative}: #[path] module trees are not allowed"));
            }
            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if file_name == "mod.rs"
                && let Some(parent) = path.parent()
                && parent.with_extension("rs").exists()
            {
                let parent_name = parent.file_name().and_then(|n| n.to_str()).unwrap_or("");
                problems.push(format!(
                    "{relative}: both {parent_name}.rs and {parent_name}/mod.rs exist"
                ));
            }
            let rel_to_pkg = path
                .strip_prefix(package)
                .map_err(|e| format!("path error: {e}"))?;
            if let Some(parent_rel) = rel_to_pkg.parent() {
                for comp in parent_rel.components() {
                    let part = comp.as_os_str().to_str().unwrap_or("");
                    if GENERIC_NAMES.contains(&part) {
                        problems.push(format!("{relative}: generic directory name '{part}'"));
                    }
                }
            }
            let first_part = rel_to_pkg
                .components()
                .next()
                .and_then(|c| c.as_os_str().to_str())
                .unwrap_or("");
            if first_part == "tests" || file_name == "tests.rs" || is_generated(&text) {
                continue;
            }
            let lines = production_lines(&text);
            let limit = if file_name == "mod.rs" {
                MOD_LIMIT
            } else {
                FILE_LIMIT
            };
            if lines <= limit {
                continue;
            }
            used.insert(relative.clone());
            match baseline.get(&relative).copied() {
                None => problems.push(format!(
                    "{relative}: {lines} production lines exceed {limit}"
                )),
                Some(allowed) if lines > allowed => problems.push(format!(
                    "{relative}: {lines} production lines exceed baseline {allowed}"
                )),
                Some(allowed) if lines < allowed => {
                    problems.push(format!("{relative}: shrank to {lines}; lower the baseline"));
                }
                Some(_) => {}
            }
        }
    }

    for stale in baseline.keys() {
        if !used.contains(stale) {
            problems.push(format!(
                "{stale}: baseline entry no longer needed; remove it"
            ));
        }
    }

    check_shrink_baseline(
        &directory_source_counts(root)?,
        dir_baseline,
        DIR_FILE_LIMIT,
        "production source files",
        &mut problems,
    );

    Ok(problems)
}

fn packages(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    for dir in PACKAGE_DIRECTORIES {
        let base = root.join(dir);
        if !base.is_dir() {
            continue;
        }
        for entry in
            fs::read_dir(&base).map_err(|e| format!("cannot read {}: {e}", base.display()))?
        {
            let path = entry
                .map_err(|e| format!("cannot read entry in {}: {e}", base.display()))?
                .path();
            if path.is_dir() {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

fn tracked_root_entries(root: &Path) -> Result<Option<BTreeSet<String>>, String> {
    if !root.join(".git").exists() {
        return Ok(None);
    }
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z"])
        .output()
        .map_err(|e| format!("failed to run git ls-files: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "git ls-files failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let mut entries = BTreeSet::new();
    for raw in output.stdout.split(|&b| b == 0) {
        if raw.is_empty() {
            continue;
        }
        let s = std::str::from_utf8(raw).map_err(|e| format!("invalid UTF-8 path in git: {e}"))?;
        let top = s.split('/').next().unwrap_or(s);
        entries.insert(top.to_owned());
    }
    Ok(Some(entries))
}

pub fn is_test_only(path: &Path) -> bool {
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let (name, directory) = if file_name == "mod.rs" {
        let Some(parent) = path.parent() else {
            return false;
        };
        let Some(grandparent) = parent.parent() else {
            return false;
        };
        let Some(name) = parent.file_name().and_then(|n| n.to_str()) else {
            return false;
        };
        (name, grandparent)
    } else {
        let Some(parent) = path.parent() else {
            return false;
        };
        let Some(stem) = path.file_stem().and_then(|n| n.to_str()) else {
            return false;
        };
        (stem, parent)
    };

    let parents = [
        directory.join("mod.rs"),
        directory.join("lib.rs"),
        directory.join("main.rs"),
        directory.with_extension("rs"),
    ];
    parents.iter().any(|parent| {
        parent.is_file()
            && fs::read_to_string(parent)
                .map(|text| has_cfg_test_mod_decl(&text, name))
                .unwrap_or(false)
    })
}

fn has_cfg_test_mod_decl(text: &str, mod_name: &str) -> bool {
    const PREFIX: &str = "#[cfg(test)]";
    let mut start = 0;
    while let Some(offset) = text[start..].find(PREFIX) {
        let mut rest = &text[start + offset + PREFIX.len()..];
        rest = rest.trim_start_matches(char::is_whitespace);
        if let Some(after_pub) = rest.strip_prefix("pub") {
            if after_pub.starts_with('(') {
                if let Some(close) = after_pub.find(')') {
                    let after_vis = &after_pub[close + 1..];
                    let trimmed = after_vis.trim_start_matches(char::is_whitespace);
                    if trimmed.len() == after_vis.len() {
                        start += offset + PREFIX.len();
                        continue;
                    }
                    rest = trimmed;
                } else {
                    start += offset + PREFIX.len();
                    continue;
                }
            } else {
                let trimmed = after_pub.trim_start_matches(char::is_whitespace);
                if trimmed.len() < after_pub.len() {
                    rest = trimmed;
                }
            }
        }
        if let Some(after_mod) = rest.strip_prefix("mod") {
            let trimmed = after_mod.trim_start_matches(char::is_whitespace);
            if trimmed.len() < after_mod.len()
                && let Some(after_name) = trimmed.strip_prefix(mod_name)
                && after_name
                    .trim_start_matches(char::is_whitespace)
                    .starts_with(';')
            {
                return true;
            }
        }
        start += offset + PREFIX.len();
    }
    false
}

pub fn production_lines(text: &str) -> usize {
    let cut = find_inline_tests_start(text).unwrap_or(text.len());
    let production = &text[..cut];
    let newlines = production.bytes().filter(|&b| b == b'\n').count();
    let trailing = usize::from(!production.is_empty() && !production.ends_with('\n'));
    newlines + trailing
}

fn find_inline_tests_start(text: &str) -> Option<usize> {
    let mut pos = 0usize;
    while pos < text.len() {
        let line_end = text[pos..].find('\n').map_or(text.len(), |i| pos + i);
        let line = &text[pos..line_end];
        let next_pos = if line_end < text.len() {
            line_end + 1
        } else {
            text.len()
        };
        if line == "#[cfg(test)]" && line_end < text.len() {
            let mut cur = next_pos;
            while cur < text.len() {
                let sub_end = text[cur..].find('\n').map_or(text.len(), |i| cur + i);
                let sub_line = &text[cur..sub_end];
                if sub_line.starts_with("#[") || sub_line.starts_with("//") {
                    if sub_end < text.len() {
                        cur = sub_end + 1;
                        continue;
                    }
                    break;
                }
                if is_mod_block_start(sub_line) {
                    return Some(pos);
                }
                break;
            }
        }
        pos = next_pos;
    }
    None
}

fn is_mod_block_start(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("mod ") else {
        return false;
    };
    let ident_len = rest
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count();
    ident_len > 0 && rest[ident_len..].starts_with(" {")
}

fn is_generated(text: &str) -> bool {
    let first = text.split('\n').next().unwrap_or("");
    first.starts_with("//! Generated") || first.starts_with("// Generated")
}

fn has_workspace_lints(text: &str) -> bool {
    let mut prev_lints = false;
    for line in text.split('\n') {
        if prev_lints && line == "workspace = true" {
            return true;
        }
        prev_lints = line == "[lints]";
    }
    false
}

fn has_path_attribute(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if bytes.get(j) == Some(&b'[') {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if bytes[j..].starts_with(b"path") {
                    j += 4;
                    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if bytes.get(j) == Some(&b'=') {
                        return true;
                    }
                }
            }
        }
        i += 1;
    }
    false
}

pub fn load_baseline(path: &Path) -> Result<BTreeMap<String, usize>, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let mut result = BTreeMap::new();
    for row in text.lines() {
        if row.trim().is_empty() || row.starts_with('#') {
            continue;
        }
        let mut parts = row.split_whitespace();
        let count_str = parts
            .next()
            .ok_or_else(|| format!("invalid baseline row in {}: {row}", path.display()))?;
        let name = parts
            .next()
            .ok_or_else(|| format!("missing path in baseline row in {}: {row}", path.display()))?;
        if parts.next().is_some() {
            return Err(format!(
                "unexpected extra column in {}: {row}",
                path.display()
            ));
        }
        let count: usize = count_str
            .parse()
            .map_err(|e| format!("invalid count '{count_str}' in {}: {e}", path.display()))?;
        result.insert(name.to_owned(), count);
    }
    Ok(result)
}

fn directory_source_counts(root: &Path) -> Result<BTreeMap<String, usize>, String> {
    let mut counts = BTreeMap::new();
    for base in DENSITY_ROOTS {
        let dir = root.join(base);
        if !dir.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        walk_files(&dir, &mut files)?;
        for path in files {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if !matches!(ext, "rs" | "kt" | "java") {
                continue;
            }
            let rel_path = path
                .strip_prefix(root)
                .map_err(|e| format!("path error: {e}"))?;
            if rel_path.components().any(|c| {
                c.as_os_str()
                    .to_str()
                    .is_some_and(|s| EXCLUDED_DIR_PARTS.contains(&s))
            }) {
                continue;
            }
            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if file_name == "tests.rs"
                || file_name.ends_with("Test.kt")
                || file_name.ends_with("Tests.kt")
                || file_name.ends_with("Test.java")
            {
                continue;
            }
            if ext == "rs" && is_test_only(&path) {
                continue;
            }
            let text = fs::read_to_string(&path)
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            if is_generated(&text) {
                continue;
            }
            let parent = path
                .parent()
                .ok_or_else(|| format!("missing parent for {}", path.display()))?;
            let parent_rel = relative_posix(parent, root)?;
            *counts.entry(parent_rel).or_insert(0) += 1;
        }
    }
    Ok(counts)
}

fn check_shrink_baseline(
    counts: &BTreeMap<String, usize>,
    baseline: &BTreeMap<String, usize>,
    limit: usize,
    unit: &str,
    problems: &mut Vec<String>,
) {
    let mut used = BTreeSet::new();
    for (name, &count) in counts {
        if count <= limit {
            continue;
        }
        used.insert(name.clone());
        match baseline.get(name).copied() {
            None => problems.push(format!("{name}: {count} {unit} exceed {limit}")),
            Some(allowed) if count > allowed => {
                problems.push(format!("{name}: {count} {unit} exceed baseline {allowed}"));
            }
            Some(allowed) if count < allowed => {
                problems.push(format!("{name}: shrank to {count}; lower the baseline"));
            }
            Some(_) => {}
        }
    }
    for stale in baseline.keys() {
        if !used.contains(stale) {
            problems.push(format!(
                "{stale}: baseline entry no longer needed; remove it"
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::{TempDir, repo_root};

    const MANIFEST: &str = "[package]\nname = \"demo\"\n\n[lints]\nworkspace = true\n";

    fn setup_tree() -> TempDir {
        let dir = TempDir::new("xtask-layout-").expect("temp dir");
        write(dir.path(), "rust/crates/demo/Cargo.toml", MANIFEST);
        write(dir.path(), "rust/crates/demo/README.md", "# demo\n");
        write(
            dir.path(),
            "rust/crates/demo/src/lib.rs",
            "//! Demo.\npub mod feature;\n",
        );
        write(
            dir.path(),
            "rust/crates/demo/src/feature/mod.rs",
            "//! Feature.\n",
        );
        dir
    }

    fn write(root: &Path, relative: &str, text: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, text).expect("write");
    }

    fn check_empty(root: &Path) -> Vec<String> {
        let empty = BTreeMap::new();
        check(root, Some(&empty), Some(&empty), None).expect("check")
    }

    #[test]
    fn conforming_tree_passes() {
        let dir = setup_tree();
        assert_eq!(check_empty(dir.path()), Vec::<String>::new());
    }

    #[test]
    fn empty_workspace_fails() {
        let dir = TempDir::new("xtask-layout-empty-").expect("temp dir");
        assert_eq!(
            check_empty(dir.path()),
            vec!["no workspace packages under rust/apps/ or rust/crates/"]
        );
    }

    #[test]
    fn package_metadata_required() {
        let dir = setup_tree();
        fs::remove_file(dir.path().join("rust/crates/demo/README.md")).expect("rm");
        write(
            dir.path(),
            "rust/crates/demo/Cargo.toml",
            "[package]\nname = \"demo\"\n",
        );
        assert_eq!(
            check_empty(dir.path()),
            vec![
                "rust/crates/demo: Cargo.toml must inherit [lints] workspace = true",
                "rust/crates/demo: missing README.md",
            ]
        );
        fs::remove_file(dir.path().join("rust/crates/demo/Cargo.toml")).expect("rm");
        assert!(
            check_empty(dir.path()).contains(&"rust/crates/demo: missing Cargo.toml".to_owned())
        );
    }

    #[test]
    fn crate_root_holds_only_entry_files() {
        let dir = setup_tree();
        write(dir.path(), "rust/crates/demo/src/extra.rs", "//! Extra.\n");
        assert_eq!(
            check_empty(dir.path()),
            vec!["rust/crates/demo/src/extra.rs: crate root holds only lib.rs/main.rs"]
        );
    }

    #[test]
    fn path_attribute_rejected_everywhere() {
        let dir = setup_tree();
        write(
            dir.path(),
            "rust/crates/demo/tests/feature.rs",
            "#[path = \"../src/feature/mod.rs\"]\nmod feature;\n",
        );
        assert_eq!(
            check_empty(dir.path()),
            vec!["rust/crates/demo/tests/feature.rs: #[path] module trees are not allowed"]
        );
    }

    #[test]
    fn file_and_directory_module_conflict() {
        let dir = setup_tree();
        write(
            dir.path(),
            "rust/crates/demo/src/feature/inner.rs",
            "//! Leaf.\n",
        );
        write(
            dir.path(),
            "rust/crates/demo/src/feature/inner/mod.rs",
            "//! Directory.\n",
        );
        assert_eq!(
            check_empty(dir.path()),
            vec!["rust/crates/demo/src/feature/inner/mod.rs: both inner.rs and inner/mod.rs exist"]
        );
    }

    #[test]
    fn generic_directory_names_rejected() {
        let dir = setup_tree();
        write(
            dir.path(),
            "rust/crates/demo/src/feature/utils/mod.rs",
            "//! Bad.\n",
        );
        assert_eq!(
            check_empty(dir.path()),
            vec!["rust/crates/demo/src/feature/utils/mod.rs: generic directory name 'utils'"]
        );
    }

    #[test]
    fn limits_count_production_lines_only() {
        let dir = setup_tree();
        let body = format!("//! Leaf.\n{}", "const A: u8 = 0;\n".repeat(599));
        let tests = format!(
            "#[cfg(test)]\n// note\n#[allow(dead_code)]\nmod tests {{\n{}}}\n",
            "fn x() {}\n".repeat(50)
        );
        write(
            dir.path(),
            "rust/crates/demo/src/feature/leaf.rs",
            &format!("{body}{tests}"),
        );
        assert_eq!(check_empty(dir.path()), Vec::<String>::new());
        write(
            dir.path(),
            "rust/crates/demo/src/feature/leaf.rs",
            &format!("{body}const B: u8 = 0;\n{tests}"),
        );
        assert_eq!(
            check_empty(dir.path()),
            vec!["rust/crates/demo/src/feature/leaf.rs: 601 production lines exceed 600"]
        );
        write(
            dir.path(),
            "rust/crates/demo/src/feature/mod.rs",
            &format!("//! Feature.\n{}", "const A: u8 = 0;\n".repeat(500)),
        );
        assert!(check_empty(dir.path()).contains(
            &"rust/crates/demo/src/feature/mod.rs: 501 production lines exceed 500".to_owned()
        ));
    }

    #[test]
    fn generated_tests_and_unterminated_files() {
        let dir = setup_tree();
        write(
            dir.path(),
            "rust/crates/demo/src/feature/data.rs",
            &format!("// Generated by tool; do not edit.\n{}", "x\n".repeat(900)),
        );
        write(
            dir.path(),
            "rust/crates/demo/tests/big.rs",
            &"x\n".repeat(900),
        );
        write(
            dir.path(),
            "rust/crates/demo/src/feature/tests.rs",
            &"x\n".repeat(900),
        );
        assert_eq!(check_empty(dir.path()), Vec::<String>::new());
        assert_eq!(production_lines("a\nb"), 2);
        assert_eq!(production_lines(""), 0);
    }

    #[test]
    fn baseline_is_shrink_only() {
        let dir = setup_tree();
        let path = "rust/crates/demo/src/feature/leaf.rs";
        write(dir.path(), path, &"x\n".repeat(650));
        let empty = BTreeMap::new();
        let b650 = BTreeMap::from([(path.to_owned(), 650)]);
        let b640 = BTreeMap::from([(path.to_owned(), 640)]);
        let b700 = BTreeMap::from([(path.to_owned(), 700)]);

        assert_eq!(
            check(dir.path(), Some(&b650), Some(&empty), None).unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(
            check(dir.path(), Some(&b640), Some(&empty), None).unwrap(),
            vec![format!("{path}: 650 production lines exceed baseline 640")]
        );
        assert_eq!(
            check(dir.path(), Some(&b700), Some(&empty), None).unwrap(),
            vec![format!("{path}: shrank to 650; lower the baseline")]
        );
        write(dir.path(), path, &"x\n".repeat(10));
        assert_eq!(
            check(dir.path(), Some(&b650), Some(&empty), None).unwrap(),
            vec![format!(
                "{path}: baseline entry no longer needed; remove it"
            )]
        );
    }

    #[test]
    fn baseline_parser() {
        let dir = TempDir::new("xtask-baseline-").expect("temp dir");
        let path = dir.path().join("baseline");
        fs::write(
            &path,
            "# comment\n\n650  rust/crates/demo/src/feature/leaf.rs\n",
        )
        .unwrap();
        assert_eq!(
            load_baseline(&path).unwrap(),
            BTreeMap::from([("rust/crates/demo/src/feature/leaf.rs".to_owned(), 650)])
        );
        fs::write(&path, "not-a-number rust/crates/x.rs\n").unwrap();
        assert!(load_baseline(&path).is_err());
    }

    #[test]
    fn root_allowlist_rejects_unexpected_tracked_entries() {
        assert_eq!(ROOT_ALLOWLIST.len(), 22);
        let dir = setup_tree();
        let empty = BTreeMap::new();
        let ok_roots = BTreeSet::from(["rust".to_owned(), "Cargo.toml".to_owned()]);
        assert_eq!(
            check(dir.path(), Some(&empty), Some(&empty), Some(&ok_roots)).unwrap(),
            Vec::<String>::new()
        );
        let bad_roots = BTreeSet::from([
            "rust".to_owned(),
            "junk.txt".to_owned(),
            "scratch".to_owned(),
        ]);
        assert_eq!(
            check(dir.path(), Some(&empty), Some(&empty), Some(&bad_roots)).unwrap(),
            vec![
                "junk.txt: unexpected tracked root entry",
                "scratch: unexpected tracked root entry",
            ]
        );
        assert!(
            Command::new("git")
                .arg("-C")
                .arg(dir.path())
                .args(["init", "-q"])
                .status()
                .unwrap()
                .success()
        );
        write(dir.path(), "unexpected_root.txt", "x\n");
        assert!(
            Command::new("git")
                .arg("-C")
                .arg(dir.path())
                .args(["add", "rust", "unexpected_root.txt"])
                .status()
                .unwrap()
                .success()
        );
        assert_eq!(
            check_empty(dir.path()),
            vec!["unexpected_root.txt: unexpected tracked root entry"]
        );
    }

    #[test]
    fn directory_density_limit_and_shrink_only_baseline() {
        let dir = setup_tree();
        let dense = "rust/crates/demo/src/feature";
        for i in 0..16 {
            write(
                dir.path(),
                &format!("{dense}/part_{i}.rs"),
                "pub fn f() {}\n",
            );
        }
        write(dir.path(), &format!("{dense}/tests.rs"), "fn t() {}\n");
        write(
            dir.path(),
            &format!("{dense}/gen.rs"),
            "// Generated\nfn g() {}\n",
        );
        assert_eq!(
            check_empty(dir.path()),
            vec![format!("{dense}: 17 production source files exceed 16")]
        );
        let empty = BTreeMap::new();
        let d17 = BTreeMap::from([(dense.to_owned(), 17)]);
        let d16 = BTreeMap::from([(dense.to_owned(), 16)]);
        let d18 = BTreeMap::from([(dense.to_owned(), 18)]);
        assert_eq!(
            check(dir.path(), Some(&empty), Some(&d17), None).unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(
            check(dir.path(), Some(&empty), Some(&d16), None).unwrap(),
            vec![format!(
                "{dense}: 17 production source files exceed baseline 16"
            )]
        );
        assert_eq!(
            check(dir.path(), Some(&empty), Some(&d18), None).unwrap(),
            vec![format!("{dense}: shrank to 17; lower the baseline")]
        );
        let kotlin_dense = "client/shared/src/commonMain/kotlin/ui";
        for i in 0..17 {
            write(
                dir.path(),
                &format!("{kotlin_dense}/Screen{i}.kt"),
                "fun s() {}\n",
            );
        }
        write(
            dir.path(),
            &format!("{kotlin_dense}/ScreenTest.kt"),
            "fun t() {}\n",
        );
        assert_eq!(
            check(dir.path(), Some(&empty), Some(&d17), None).unwrap(),
            vec![format!(
                "{kotlin_dense}: 17 production source files exceed 16"
            )]
        );
    }

    #[test]
    fn repository_tree_passes() {
        let root = repo_root().expect("repo root");
        assert_eq!(
            check(&root, None, None, None).unwrap(),
            Vec::<String>::new()
        );
    }
}
