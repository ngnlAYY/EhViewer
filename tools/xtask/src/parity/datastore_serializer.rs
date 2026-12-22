//! DataStore 1.2.1 serializer oracle parity lane (`datastore-serializer`).

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::parity::inputs;
use crate::sha256::sha256_hex;
use crate::support::{TempDir, extract_jar_entries, jdk_tool, run_checked};

/// The oracle's classpath, by input name.
const ARTIFACTS: &[&str] = &[
    "datastore-core-android",
    "datastore-preferences-core-android",
    "datastore-core-okio-jvm",
    "datastore-preferences-proto",
    "datastore-preferences-external-protobuf",
    "okio-jvm",
    "kotlin-stdlib",
];

pub fn run(root: &Path, update: bool) -> Result<(), String> {
    let lane = root.join("tools/parity/datastore-serializer");
    let inputs = lane.join("inputs");
    let committed = lane.join("cases.tsv");
    let jar_bin = jdk_tool("jar")?;
    let javac_bin = jdk_tool("javac")?;
    let java_bin = jdk_tool("java")?;

    let scratch = TempDir::new("datastore-serializer-")?;
    let cp_entries = build_classpath(root, &jar_bin, scratch.path())?;
    let jars = join_classpath(&cp_entries)?;
    let classes = scratch.path().join("classes");
    fs::create_dir_all(&classes)
        .map_err(|e| format!("cannot create {}: {e}", classes.display()))?;

    let mut compile = Command::new(&javac_bin);
    compile
        .arg("-Xlint:-unchecked")
        .arg("-cp")
        .arg(&jars)
        .arg("-d")
        .arg(&classes)
        .arg(lane.join("SerializerOracle.java"));
    run_checked(&mut compile, "javac SerializerOracle.java")?;

    let output_path = scratch.path().join("cases.tsv");
    let run_cp = join_classpath(&[vec![classes], cp_entries].concat())?;
    let mut run_oracle = Command::new(&java_bin);
    run_oracle
        .arg("-XX:-UsePerfData")
        .arg("-cp")
        .arg(&run_cp)
        .arg("SerializerOracle")
        .arg(&inputs)
        .arg(&output_path)
        .stderr(Stdio::null());
    let status = run_oracle
        .status()
        .map_err(|e| format!("failed to run java SerializerOracle: {e}"))?;
    if !status.success() {
        return Err(format!("java SerializerOracle failed ({status})"));
    }

    let generated = fs::read(&output_path)
        .map_err(|e| format!("cannot read {}: {e}", output_path.display()))?;
    let generated_cases = line_count(&generated).saturating_sub(1);
    if update {
        fs::write(&committed, &generated)
            .map_err(|e| format!("cannot write {}: {e}", committed.display()))?;
        println!("wrote {generated_cases} cases");
        return Ok(());
    }

    let expected =
        fs::read(&committed).map_err(|e| format!("cannot read {}: {e}", committed.display()))?;
    if generated != expected {
        let old_lines: BTreeSet<&[u8]> = expected
            .split(|&b| b == b'\n')
            .filter(|l| !l.is_empty())
            .collect();
        let new_lines: BTreeSet<&[u8]> = generated
            .split(|&b| b == b'\n')
            .filter(|l| !l.is_empty())
            .collect();
        let mut names = BTreeSet::new();
        for line in old_lines.symmetric_difference(&new_lines) {
            let first = line.split(|&b| b == b'\t').next().unwrap_or(line);
            names.insert(String::from_utf8_lossy(first).into_owned());
        }
        let sample: Vec<String> = names.into_iter().take(10).collect();
        return Err(format!(
            "oracle drift: {} committed, {generated_cases} generated cases; differing: {}",
            line_count(&expected).saturating_sub(1),
            sample.join(", ")
        ));
    }
    println!("DataStore serializer oracle: {generated_cases} cases match");
    Ok(())
}

fn build_classpath(root: &Path, jar_bin: &Path, scratch: &Path) -> Result<Vec<PathBuf>, String> {
    let mut entries = Vec::with_capacity(ARTIFACTS.len());
    for (index, name) in ARTIFACTS.iter().enumerate() {
        let (input, path) = inputs::verified(root, name)?;
        let Some(expected_classes) = input.classes_sha256 else {
            entries.push(path);
            continue;
        };
        let extract_dir = scratch.join(format!("aar-extract-{index}"));
        extract_jar_entries(jar_bin, &path, &["classes.jar"], &extract_dir)?;
        let classes_jar = extract_dir.join("classes.jar");
        let classes_bytes = fs::read(&classes_jar)
            .map_err(|e| format!("cannot read extracted classes.jar: {e}"))?;
        if sha256_hex(&classes_bytes) != expected_classes {
            return Err(format!("classes.jar drift: {name}"));
        }
        let dest_jar = scratch.join(format!("aar-{index}.jar"));
        fs::rename(&classes_jar, &dest_jar)
            .map_err(|e| format!("cannot move {}: {e}", dest_jar.display()))?;
        entries.push(dest_jar);
    }
    Ok(entries)
}

fn join_classpath(paths: &[PathBuf]) -> Result<OsString, String> {
    std::env::join_paths(paths).map_err(|e| format!("invalid classpath: {e}"))
}

fn line_count(data: &[u8]) -> usize {
    data.split(|&b| b == b'\n')
        .filter(|l| !l.is_empty())
        .count()
}
