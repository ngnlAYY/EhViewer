//! JVM UTF-8 decoder oracle parity lane (`jvm-utf8`).

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::json::{self, Json};
use crate::parity::inputs;
use crate::sha256::sha256_hex;
use crate::support::jdk_tool;

pub const GOLDEN_SIZE: usize = 5_174_663;
pub const GOLDEN_CASES: usize = 258_862;
pub const GOLDEN_HASH: &str = "6ad30e1b16a84cc3a0e4de263fd6e878c9ffa55a32d5f483a02d5b8797a0fc42";

const FAMILIES: &[(&str, i64)] = &[
    ("empty", 1),
    ("single_bytes_exhaustive", 256),
    ("two_bytes_exhaustive", 65_536),
    ("three_byte_leads_all_second_boundary_third", 40_960),
    (
        "four_byte_leads_all_second_boundary_truncated_third",
        12_800,
    ),
    ("four_byte_leads_all_second_boundary_third_fourth", 128_000),
    ("all_encoded_surrogates", 2_048),
    ("adjacent_ascii_error_multibyte_extreme_triples", 9_261),
];

const REQUIRED_PINS: &[&str] = &["Oracle.java"];

pub fn run(root: &Path) -> Result<(), String> {
    let lane = root.join("tools/parity/jvm-utf8");
    let build = match env::var_os("JVM_UTF8_BUILD") {
        Some(val) => {
            let p = PathBuf::from(val);
            if p.is_absolute() {
                p
            } else {
                env::current_dir()
                    .map_err(|e| format!("cannot get cwd: {e}"))?
                    .join(p)
            }
        }
        None => lane.join("build"),
    };
    fs::create_dir_all(&build).map_err(|e| format!("cannot create {}: {e}", build.display()))?;

    let pins = bind(root, &lane.join("pins.json"))?;
    println!("{} pins match", pins.len());

    let (_, proto_jar) = inputs::verified(root, "datastore-preferences-proto")?;
    let (_, protobuf_jar) = inputs::verified(root, "datastore-preferences-external-protobuf")?;
    let javac_bin = jdk_tool("javac")?;
    let java_bin = jdk_tool("java")?;
    check_jdk_major(root, &java_bin)?;

    let classpath = std::env::join_paths([&proto_jar, &protobuf_jar])
        .map_err(|e| format!("invalid classpath: {e}"))?;

    let mut compile = Command::new(&javac_bin);
    apply_clean_java_env(&mut compile, &build);
    compile
        .arg("-J-XX:-UsePerfData")
        .arg(format!("-J-Djava.io.tmpdir={}", build.display()))
        .arg("-cp")
        .arg(&classpath)
        .arg("-d")
        .arg(&build)
        .arg(lane.join("Oracle.java"));
    run_tool(&mut compile, "javac Oracle.java")?;

    let run_cp = std::env::join_paths([&build, &proto_jar, &protobuf_jar])
        .map_err(|e| format!("invalid classpath: {e}"))?;
    let oracle_bin = build.join("oracle.bin");
    let mut exec = Command::new(&java_bin);
    apply_clean_java_env(&mut exec, &build);
    exec.arg("-XX:-UsePerfData")
        .arg(format!("-Djava.io.tmpdir={}", build.display()))
        .arg("-Xmx256m")
        .arg("--sun-misc-unsafe-memory-access=allow")
        .arg("-cp")
        .arg(&run_cp)
        .arg("Oracle")
        .arg(&oracle_bin)
        .arg(root.join("tools/parity/datastore-serializer/inputs"));
    run_tool(&mut exec, "java Oracle")?;

    let cases = replay(&oracle_bin)?;
    println!("oracle output matches the frozen digest: {cases} cases");
    Ok(())
}

/// The oracle output is pinned for one major version of the JDK,
/// `.java-version`'s; any build of it serves.
fn check_jdk_major(root: &Path, java: &Path) -> Result<(), String> {
    let read = |path: &Path| {
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
    };
    let wanted = read(&root.join(".java-version"))?;
    let java = fs::canonicalize(java).map_err(|e| format!("cannot resolve the JDK: {e}"))?;
    let release = java
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| "cannot resolve the JDK home".to_owned())?
        .join("release");
    let release = read(&release)?;
    let found = major_version(&release);
    if found != Some(wanted.trim()) {
        return Err(format!(
            "the JDK is version {}, not {}; set JAVA_HOME",
            found.unwrap_or("unknown"),
            wanted.trim()
        ));
    }
    Ok(())
}

/// The major version in a JDK's `release` file.
fn major_version(release: &str) -> Option<&str> {
    release
        .lines()
        .find_map(|line| line.strip_prefix("JAVA_VERSION=\""))?
        .split(['.', '"', '-', '+'])
        .next()
}

fn apply_clean_java_env(cmd: &mut Command, build: &Path) {
    cmd.env("TMPDIR", build);
    for var in ["JAVA_TOOL_OPTIONS", "_JAVA_OPTIONS", "JDK_JAVA_OPTIONS"] {
        cmd.env_remove(var);
    }
}

fn run_tool(cmd: &mut Command, label: &str) -> Result<(), String> {
    let out = cmd
        .output()
        .map_err(|e| format!("failed to run {label}: {e}"))?;
    if !out.status.success() {
        let mut combined = out.stdout;
        combined.extend_from_slice(&out.stderr);
        return Err(format!(
            "{label} failed:\n{}",
            String::from_utf8_lossy(&combined)
        ));
    }
    Ok(())
}

pub fn bounded(path: &Path, maximum: usize) -> Result<Vec<u8>, String> {
    let file = fs::File::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    let mut buf = Vec::new();
    let mut limited = file.take((maximum as u64) + 1);
    limited
        .read_to_end(&mut buf)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if buf.len() > maximum {
        return Err(format!("{} is larger than {maximum} bytes", path.display()));
    }
    Ok(buf)
}

pub fn document(path: &Path) -> Result<Json, String> {
    let bytes = bounded(path, 2_097_152)?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|e| format!("invalid UTF-8 in {}: {e}", path.display()))?;
    json::parse_unique(text)
}

pub fn digest(path: &Path) -> Result<String, String> {
    let bytes = bounded(path, 536_870_912)?;
    Ok(sha256_hex(&bytes))
}

pub fn parse_golden(data: &[u8], expected_cases: usize) -> Result<usize, String> {
    if data.get(..4) != Some(b"JU01") {
        return Err("bad magic".to_owned());
    }
    let mut pos = 4usize;
    let take = |pos: &mut usize, len: usize| -> Result<&[u8], String> {
        let end = pos
            .checked_add(len)
            .ok_or_else(|| "truncated record".to_owned())?;
        if end > data.len() {
            return Err("truncated record".to_owned());
        }
        let slice = &data[*pos..end];
        *pos = end;
        Ok(slice)
    };

    let mut count = 0usize;
    loop {
        let length = usize::from(take(&mut pos, 1)?[0]);
        if length == 255 {
            let trailer = take(&mut pos, 4)?;
            let trailer_count =
                u32::from_be_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]) as usize;
            if trailer_count != count || count != expected_cases || pos != data.len() {
                return Err("bad trailer".to_owned());
            }
            return Ok(count);
        }
        if length > 64 || count >= expected_cases {
            return Err("bad record".to_owned());
        }
        let _input = take(&mut pos, length)?;
        let units = usize::from(take(&mut pos, 1)?[0]);
        if units > 64 {
            return Err("bad unit count".to_owned());
        }
        let utf16_bytes = take(&mut pos, units * 2)?;
        let canonical_len_bytes = take(&mut pos, 2)?;
        let canonical_len = usize::from(u16::from_be_bytes([
            canonical_len_bytes[0],
            canonical_len_bytes[1],
        ]));
        let canonical = take(&mut pos, canonical_len)?;

        let pairs = utf16_bytes.as_chunks().0.iter();
        let u16s: Vec<u16> = pairs.map(|pair| u16::from_be_bytes(*pair)).collect();
        let decoded =
            String::from_utf16(&u16s).map_err(|_| "invalid UTF-16 in record".to_owned())?;
        if decoded.as_bytes() != canonical {
            return Err("UTF-16 and UTF-8 disagree".to_owned());
        }
        count += 1;
    }
}

pub fn replay(path: &Path) -> Result<usize, String> {
    let data = bounded(path, GOLDEN_SIZE)?;
    if data.len() != GOLDEN_SIZE || sha256_hex(&data) != GOLDEN_HASH {
        return Err("oracle output differs from the pinned digest".to_owned());
    }
    parse_golden(&data, GOLDEN_CASES)
}

pub fn frozen(path: &Path) -> Result<(), String> {
    let result = document(path)?;
    let sha = result.get("sha256").and_then(Json::as_str);
    let len = result.get("byte_length").and_then(Json::as_i64);
    let cases = result.get("cases").and_then(Json::as_i64);
    if sha != Some(GOLDEN_HASH)
        || len != Some(GOLDEN_SIZE as i64)
        || cases != Some(GOLDEN_CASES as i64)
    {
        return Err("descriptor differs from the pinned oracle output".to_owned());
    }
    let Some(families_obj) = result.get("families").and_then(Json::as_object) else {
        return Err("descriptor families differ".to_owned());
    };
    let expected_families: BTreeMap<String, Json> = FAMILIES
        .iter()
        .map(|(k, v)| ((*k).to_owned(), Json::Int(*v)))
        .collect();
    if families_obj != &expected_families {
        return Err("descriptor families differ".to_owned());
    }
    let sum: i64 = FAMILIES.iter().map(|(_, v)| *v).sum();
    if sum != GOLDEN_CASES as i64 {
        return Err("descriptor families differ".to_owned());
    }
    Ok(())
}

pub fn bind(root: &Path, manifest_path: &Path) -> Result<BTreeMap<String, String>, String> {
    let doc = document(manifest_path)?;
    let files_obj = doc
        .get("files")
        .and_then(Json::as_object)
        .ok_or_else(|| "pins manifest missing files object".to_owned())?;
    let mut files = BTreeMap::new();
    for (name, val) in files_obj {
        let expected = val.as_str().ok_or_else(|| format!("bad pin {name}"))?;
        let path = Path::new(name);
        let is_hex_64 = expected.len() == 64
            && expected
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !is_hex_64 || path.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err(format!("bad pin {name}"));
        }
        let target = if path.is_absolute() {
            path.to_path_buf()
        } else {
            root.join(path)
        };
        if digest(&target)? != expected {
            return Err(format!("{name} differs from its pin"));
        }
        files.insert(name.clone(), expected.to_owned());
    }
    for needle in REQUIRED_PINS {
        if !files.keys().any(|name| name.contains(needle)) {
            return Err(format!("missing pin {needle}"));
        }
    }
    frozen(&root.join("tools/parity/jvm-utf8/frozen-jvm.json"))?;
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::{TempDir, repo_root};

    fn record(raw: &[u8], text: &str) -> Vec<u8> {
        let utf16: Vec<u16> = text.encode_utf16().collect();
        let canonical = text.as_bytes();
        let mut out = Vec::new();
        out.push(raw.len() as u8);
        out.extend_from_slice(raw);
        out.push(utf16.len() as u8);
        for unit in utf16 {
            out.extend_from_slice(&unit.to_be_bytes());
        }
        out.extend_from_slice(&(canonical.len() as u16).to_be_bytes());
        out.extend_from_slice(canonical);
        out
    }

    fn golden(records: &[Vec<u8>]) -> Vec<u8> {
        let mut out = b"JU01".to_vec();
        for rec in records {
            out.extend_from_slice(rec);
        }
        out.push(0xff);
        out.extend_from_slice(&(records.len() as u32).to_be_bytes());
        out
    }

    #[test]
    fn accepts_consistent_records() {
        let data = golden(&[
            record(b"", ""),
            record(b"a", "a"),
            record("é".as_bytes(), "é"),
        ]);
        assert_eq!(parse_golden(&data, 3).unwrap(), 3);
    }

    #[test]
    fn rejects_bad_magic() {
        let mut data = golden(&[]);
        data[..4].copy_from_slice(b"XX01");
        assert!(parse_golden(&data, 0).is_err());
    }

    #[test]
    fn rejects_count_mismatch() {
        let data = golden(&[record(b"a", "a")]);
        assert!(parse_golden(&data, 2).is_err());
    }

    #[test]
    fn rejects_truncation() {
        let mut data = golden(&[record(b"a", "a")]);
        data.truncate(data.len() - 2);
        assert!(parse_golden(&data, 1).is_err());
    }

    #[test]
    fn rejects_trailing_bytes() {
        let mut data = golden(&[record(b"a", "a")]);
        data.push(b'x');
        assert!(parse_golden(&data, 1).is_err());
    }

    #[test]
    fn rejects_disagreeing_utf16_and_utf8() {
        let mut bad = vec![1, b'a', 1];
        bad.extend_from_slice(&(b'a' as u16).to_be_bytes());
        bad.extend_from_slice(&1u16.to_be_bytes());
        bad.push(b'b');
        assert!(parse_golden(&golden(&[bad]), 1).is_err());
    }

    #[test]
    fn rejects_oversized_input() {
        let mut bad = vec![65u8];
        bad.extend_from_slice(&[0u8; 65]);
        assert!(parse_golden(&golden(&[bad]), 1).is_err());
    }

    #[test]
    fn replay_rejects_wrong_digest() {
        let dir = TempDir::new("xtask-jvm-replay-").unwrap();
        let path = dir.path().join("oracle.bin");
        fs::write(&path, vec![0u8; GOLDEN_SIZE]).unwrap();
        assert!(replay(&path).is_err());
    }

    #[test]
    fn committed_pins_name_repository_files_only() {
        let root = repo_root().unwrap();
        let pins = bind(&root, &root.join("tools/parity/jvm-utf8/pins.json")).unwrap();
        assert!(pins.keys().all(|name| Path::new(name).is_relative()));
    }

    #[test]
    fn jdk_major_version_comes_from_the_release_file() {
        let release = "IMPLEMENTOR=\"x\"\nJAVA_VERSION=\"25.0.5.1\"\n";
        assert_eq!(major_version(release), Some("25"));
        assert_eq!(major_version("JAVA_VERSION=\"26\"\n"), Some("26"));
        assert_eq!(major_version("IMPLEMENTOR=\"x\"\n"), None);
    }

    #[test]
    fn bind_rejects_drifted_file() {
        let root = repo_root().unwrap();
        let dir = TempDir::new("xtask-jvm-bind-").unwrap();
        let manifest = dir.path().join("pins.json");
        let target = dir.path().join("file");
        fs::write(&target, b"x").unwrap();
        let zeros = "0".repeat(64);
        fs::write(
            &manifest,
            format!(r#"{{"files": {{"{}": "{zeros}"}}}}"#, target.display()),
        )
        .unwrap();
        assert!(bind(&root, &manifest).is_err());
    }

    #[test]
    fn bind_rejects_duplicate_keys() {
        let root = repo_root().unwrap();
        let dir = TempDir::new("xtask-jvm-dup-").unwrap();
        let manifest = dir.path().join("pins.json");
        fs::write(&manifest, r#"{"files": {}, "files": {}}"#).unwrap();
        assert!(bind(&root, &manifest).is_err());
    }

    #[test]
    fn descriptor_matches_pinned_output() {
        let root = repo_root().unwrap();
        frozen(&root.join("tools/parity/jvm-utf8/frozen-jvm.json")).unwrap();
    }
}
