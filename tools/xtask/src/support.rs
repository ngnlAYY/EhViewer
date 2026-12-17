//! Shared repository, filesystem, process, JDK, and temp-directory helpers.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

const FALLBACK_JAVA_HOME: &str = "/usr/lib/jvm/java-25-openjdk-amd64";

pub fn repo_root() -> Result<PathBuf, String> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| "cannot resolve repository root from CARGO_MANIFEST_DIR".to_owned())?;
    Ok(root.to_path_buf())
}

pub fn gradle_cache_root() -> Result<PathBuf, String> {
    let base = if let Some(home) = env::var_os("GRADLE_USER_HOME") {
        PathBuf::from(home)
    } else if let Some(home) = env::var_os("HOME") {
        PathBuf::from(home).join(".gradle")
    } else {
        return Err("neither GRADLE_USER_HOME nor HOME is set".to_owned());
    };
    Ok(base.join("caches/modules-2/files-2.1"))
}

pub fn jdk_tool(name: &str) -> Result<PathBuf, String> {
    if let Some(home) = env::var_os("JAVA_HOME") {
        let candidate = PathBuf::from(home).join("bin").join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
        return Err(format!("{name} not found under JAVA_HOME"));
    }
    let fallback = Path::new(FALLBACK_JAVA_HOME).join("bin").join(name);
    if fallback.is_file() {
        return Ok(fallback);
    }
    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err(format!("{name} not found; set JAVA_HOME"))
}

pub fn relative_posix(path: &Path, root: &Path) -> Result<String, String> {
    let rel = path
        .strip_prefix(root)
        .map_err(|_| format!("{} is outside {}", path.display(), root.display()))?;
    let mut parts = Vec::new();
    for component in rel.components() {
        let s = component
            .as_os_str()
            .to_str()
            .ok_or_else(|| format!("non-UTF-8 path: {}", path.display()))?;
        parts.push(s);
    }
    Ok(parts.join("/"))
}

pub fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("cannot read directory {}: {e}", dir.display()))?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("cannot read directory entry in {}: {e}", dir.display()))?;
    entries.sort();
    for path in entries {
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("cannot stat {}: {e}", path.display()))?;
        if meta.is_dir() {
            walk_files(&path, out)?;
        } else if meta.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

pub fn run_checked(cmd: &mut Command, label: &str) -> Result<Output, String> {
    let output = cmd
        .output()
        .map_err(|e| format!("failed to run {label}: {e}"))?;
    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "{label} failed ({}):\n{stdout}{stderr}",
            output.status
        ));
    }
    Ok(output)
}

pub fn extract_jar_entries(
    jar_bin: &Path,
    archive: &Path,
    entries: &[&str],
    dest_dir: &Path,
) -> Result<(), String> {
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("cannot create {}: {e}", dest_dir.display()))?;
    let mut cmd = Command::new(jar_bin);
    cmd.current_dir(dest_dir).arg("xf").arg(archive);
    for entry in entries {
        cmd.arg(entry);
    }
    run_checked(&mut cmd, "jar xf")?;
    Ok(())
}

pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(prefix: &str) -> Result<Self, String> {
        Self::in_parent(&env::temp_dir(), prefix)
    }

    pub fn in_parent(parent: &Path, prefix: &str) -> Result<Self, String> {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = parent.join(format!("{prefix}{pid}-{seq}"));
        fs::create_dir_all(&path)
            .map_err(|e| format!("cannot create temp dir {}: {e}", path.display()))?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
