//! The documentation gate: links that lead nowhere, and translations that no
//! longer say what their English source says.
//!
//! A translation lies at `docs/i18n/<language>/` under the name of its source,
//! which is the README of the repository or a document of `docs/`. Its first line
//! names the source and the start of the SHA-256 of the text it translates, so a
//! change of the source fails the gate until its translations follow.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::sha256::sha256_hex;

const TRANSLATIONS: &str = "docs/i18n";
const README: &str = "README.md";
/// Upstream sources, whose documents are not ours.
const VENDORED: &str = "rust/vendor/";
const HASH_LENGTH: usize = 12;

pub fn run(root: &Path, update: bool) -> Result<(), String> {
    let documents = documents(root)?;
    if update {
        for path in documents.iter().filter(|path| source_of(path).is_some()) {
            mark(root, path)?;
        }
    }
    let problems = check(root, &documents)?;
    for problem in &problems {
        eprintln!("{problem}");
    }
    if problems.is_empty() {
        println!("Documentation passed ({} documents)", documents.len());
        Ok(())
    } else {
        Err(format!(
            "Documentation failed with {} problem(s)",
            problems.len()
        ))
    }
}

/// The Markdown files of the repository that exist and are not ignored.
fn documents(root: &Path) -> Result<BTreeSet<String>, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z", "--cached", "--others"])
        .args(["--exclude-standard", "--", "*.md"])
        .output()
        .map_err(|error| format!("failed to run git ls-files: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git ls-files failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let paths = String::from_utf8(output.stdout)
        .map_err(|error| format!("invalid UTF-8 path in git: {error}"))?;
    Ok(paths
        .split('\0')
        .filter(|path| !path.is_empty() && !path.starts_with(VENDORED))
        .filter(|path| root.join(path).is_file())
        .map(str::to_owned)
        .collect())
}

fn check(root: &Path, documents: &BTreeSet<String>) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    for path in documents {
        let text = read(root, path)?;
        for link in links(&text) {
            if let Some(problem) = follow(root, path, &link)? {
                problems.push(format!("{path}: {problem}"));
            }
        }
        if let Some(source) = source_of(path) {
            compare(root, path, &text, &source, &mut problems)?;
        }
    }
    let readmes: Vec<&String> = documents
        .iter()
        .filter(|path| *path == README || source_of(path).as_deref() == Some(README))
        .collect();
    for path in &readmes {
        let linked: BTreeSet<PathBuf> = links(&read(root, path)?)
            .iter()
            .map(|link| resolve(path, link.split('#').next().unwrap_or(link)))
            .collect();
        for other in readmes.iter().filter(|other| other != &path) {
            if !linked.contains(Path::new(other)) {
                problems.push(format!("{path}: no link to the README {other}"));
            }
        }
    }
    Ok(problems)
}

fn read(root: &Path, path: &str) -> Result<String, String> {
    fs::read_to_string(root.join(path)).map_err(|error| format!("cannot read {path}: {error}"))
}

/// The document that `path` translates, when it is a translation.
fn source_of(path: &str) -> Option<String> {
    let (_language, name) = path
        .strip_prefix(TRANSLATIONS)?
        .strip_prefix('/')?
        .split_once('/')?;
    Some(if name == README {
        name.to_owned()
    } else {
        format!("docs/{name}")
    })
}

fn marker(root: &Path, source: &str) -> Result<String, String> {
    let hash = sha256_hex(read(root, source)?.as_bytes());
    Ok(format!(
        "<!-- Translates {source} {} -->",
        &hash[..HASH_LENGTH]
    ))
}

/// Records that the translation at `path` follows its source as it is now.
fn mark(root: &Path, path: &str) -> Result<(), String> {
    let Some(source) = source_of(path) else {
        return Ok(());
    };
    let text = read(root, path)?;
    let body = match text.split_once('\n') {
        Some((first, rest)) if first.starts_with("<!-- Translates ") => rest,
        _ => &text,
    };
    let marked = format!("{}\n{body}", marker(root, &source)?);
    if marked == text {
        return Ok(());
    }
    fs::write(root.join(path), marked).map_err(|error| format!("cannot write {path}: {error}"))
}

fn compare(
    root: &Path,
    path: &str,
    text: &str,
    source: &str,
    problems: &mut Vec<String>,
) -> Result<(), String> {
    if !root.join(source).is_file() {
        problems.push(format!("{path}: translates {source}, which does not exist"));
        return Ok(());
    }
    if text.lines().next() != Some(marker(root, source)?.as_str()) {
        problems.push(format!(
            "{path}: {source} says something else than what this translates; \
             bring it up to date, then run `cargo xtask docs --update`"
        ));
    }
    let original = read(root, source)?;
    let levels = |text: &str| -> Vec<usize> {
        headings(text)
            .iter()
            .map(|heading| heading.bytes().take_while(|byte| *byte == b'#').count())
            .collect()
    };
    if levels(text) != levels(&original) {
        problems.push(format!("{path}: other headings than {source}"));
    }
    if blocks(text) != blocks(&original) {
        problems.push(format!("{path}: other code blocks than {source}"));
    }
    Ok(())
}

/// The lines of `text`, each with whether it is in or delimits a fenced block.
fn lines(text: &str) -> impl Iterator<Item = (bool, &str)> {
    let mut fenced = false;
    text.lines().map(move |line| {
        let delimiter = line.trim_start().starts_with("```");
        let inside = fenced || delimiter;
        fenced ^= delimiter;
        (inside, line)
    })
}

fn headings(text: &str) -> Vec<&str> {
    lines(text)
        .filter(|(fenced, line)| {
            let title = line.trim_start_matches('#');
            !fenced && title.len() < line.len() && title.starts_with(' ')
        })
        .map(|(_, line)| line)
        .collect()
}

fn blocks(text: &str) -> Vec<&str> {
    lines(text)
        .filter(|(fenced, _)| *fenced)
        .map(|(_, line)| line)
        .collect()
}

/// The targets of the links and images of `text` that lead into the repository.
fn links(text: &str) -> Vec<String> {
    let prose: Vec<&str> = lines(text)
        .filter(|(fenced, _)| !fenced)
        .map(|(_, line)| line)
        .collect();
    // Every second part between backquotes is code.
    let prose = prose.join("\n");
    let prose: String = prose.split('`').step_by(2).collect();
    [("](", ')'), ("src=\"", '"'), ("href=\"", '"')]
        .into_iter()
        .flat_map(|(start, end)| {
            prose
                .split(start)
                .skip(1)
                .filter_map(move |rest| rest.split_once(end))
                .map(|(target, _)| target.to_owned())
                .collect::<Vec<_>>()
        })
        .filter(|target| !target.contains("://") && !target.starts_with("mailto:"))
        .collect()
}

/// The path, from the root of the repository, that `target` names in the
/// document `path`.
fn resolve(path: &str, target: &str) -> PathBuf {
    let mut resolved = PathBuf::new();
    let from = Path::new(path).parent().unwrap_or(Path::new(""));
    for component in from.join(target).components() {
        match component {
            Component::ParentDir => {
                resolved.pop();
            }
            Component::CurDir => {}
            other => resolved.push(other),
        }
    }
    resolved
}

/// What is wrong with the link `link` of the document `path`.
fn follow(root: &Path, path: &str, link: &str) -> Result<Option<String>, String> {
    let (target, anchor) = link.split_once('#').unwrap_or((link, ""));
    let resolved = if target.is_empty() {
        PathBuf::from(path)
    } else {
        resolve(path, target)
    };
    if !root.join(&resolved).exists() {
        return Ok(Some(format!("the link {link} leads nowhere")));
    }
    if anchor.is_empty() || resolved.extension().is_none_or(|kind| kind != "md") {
        return Ok(None);
    }
    let text = read(root, &resolved.to_string_lossy())?;
    let found = headings(&text).iter().any(|title| slug(title) == anchor);
    Ok((!found).then(|| format!("the link {link} names no heading")))
}

/// The anchor GitHub gives a heading.
fn slug(heading: &str) -> String {
    let mut text = heading.trim_start_matches('#').trim().to_owned();
    while let Some((before, rest)) = text.split_once("](") {
        let after = rest.split_once(')').map_or("", |(_, after)| after);
        text = format!("{before}{after}");
    }
    text.to_lowercase()
        .chars()
        .filter_map(|letter| match letter {
            ' ' => Some('-'),
            '-' | '_' => Some(letter),
            _ => letter.is_alphanumeric().then_some(letter),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::{TempDir, repo_root};

    const SOURCE: &str =
        "# App\n\n[日本語](docs/i18n/ja/README.md)\n\n## Build it\n\n```sh\nmake\n```\n";
    const JAPANESE: &str =
        "# アプリ\n\n[English](../../../README.md)\n\n## ビルド\n\n```sh\nmake\n```\n";

    fn write(root: &Path, relative: &str, text: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, text).expect("write");
    }

    /// A repository with a README and its Japanese translation.
    fn translated() -> TempDir {
        let directory = TempDir::new("xtask-docs-").expect("temp dir");
        let root = directory.path();
        let created = Command::new("git").arg("init").arg("-q").arg(root).status();
        assert!(created.expect("git").success());
        write(root, README, SOURCE);
        write(root, "docs/i18n/ja/README.md", JAPANESE);
        directory
    }

    fn problems(root: &Path) -> Vec<String> {
        check(root, &documents(root).expect("documents")).expect("check")
    }

    #[test]
    fn a_translation_follows_its_source_until_that_changes() {
        let directory = translated();
        let root = directory.path();
        let behind = [
            "docs/i18n/ja/README.md: README.md says something else than what this translates; \
             bring it up to date, then run `cargo xtask docs --update`",
        ];
        assert_eq!(problems(root), behind);
        run(root, true).unwrap();
        run(root, true).unwrap();
        assert_eq!(problems(root), [""; 0]);
        write(root, README, &SOURCE.replace("it", "all"));
        assert_eq!(problems(root), behind);
        assert!(run(root, false).is_err());
    }

    #[test]
    fn a_translation_keeps_the_headings_and_the_code_of_its_source() {
        let directory = translated();
        let root = directory.path();
        let changed = JAPANESE.replace("## ", "### ").replace("make", "ninja");
        write(root, "docs/i18n/ja/README.md", &changed);
        assert_eq!(
            run(root, true).unwrap_err(),
            "Documentation failed with 2 problem(s)"
        );
        assert_eq!(
            problems(root),
            [
                "docs/i18n/ja/README.md: other headings than README.md",
                "docs/i18n/ja/README.md: other code blocks than README.md",
            ]
        );
        write(root, "docs/i18n/ja/gone.md", "# 無い\n");
        run(root, true).unwrap_err();
    }

    #[test]
    fn every_readme_links_to_the_others() {
        let directory = translated();
        let root = directory.path();
        write(
            root,
            "docs/i18n/ko/README.md",
            &JAPANESE.replace("アプリ", "앱"),
        );
        run(root, true).unwrap_err();
        assert_eq!(
            problems(root),
            [
                "README.md: no link to the README docs/i18n/ko/README.md",
                "docs/i18n/ja/README.md: no link to the README docs/i18n/ko/README.md",
                "docs/i18n/ko/README.md: no link to the README docs/i18n/ja/README.md",
            ]
        );
    }

    #[test]
    fn links_lead_to_files_and_headings() {
        let directory = TempDir::new("xtask-docs-links-").expect("temp dir");
        let root = directory.path();
        write(
            root,
            "docs/a.md",
            "# A `b` & [c](d.md)!\n[own](#a-b--c)\n[none](#b)\n[site](https://host.test/x)\n\
             `[code](gone.md)`\n```text\n[block](gone.md)\n# no heading\n```\n\
             <img src=\"gone.png\">\n[up](../README.md#top)\n",
        );
        write(root, "docs/d.md", "[file](../other.txt#any)\n");
        write(root, "README.md", "# Top\n[a](docs/a.md#a-b--c)\n");
        write(root, "other.txt", "");
        let documents = ["README.md", "docs/a.md", "docs/d.md"];
        let documents = documents.map(str::to_owned).into_iter().collect();
        assert_eq!(
            check(root, &documents).unwrap(),
            [
                "docs/a.md: the link #b names no heading",
                "docs/a.md: the link gone.png leads nowhere",
            ]
        );
    }

    #[test]
    fn anchors_are_those_of_github() {
        assert_eq!(slug("## Android release APK"), "android-release-apk");
        assert_eq!(slug("### 1. Reader (`ui`) — zoom"), "1-reader-ui--zoom");
        assert_eq!(slug("## 构建 与 测试"), "构建-与-测试");
    }

    #[test]
    fn the_documentation_of_the_repository_passes() {
        let root = repo_root().expect("repo root");
        assert_eq!(problems(&root), [""; 0]);
    }
}
