//! Ktor 3.5.0 cookie codec oracle parity lane (`ktor-cookies`).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::parity::inputs;
use crate::support::{TempDir, jdk_tool, run_checked};

/// The oracle's classpath, by input name.
const ARTIFACTS: &[&str] = &[
    "ktor-http-jvm",
    "ktor-utils-jvm",
    "ktor-io-jvm",
    "kotlinx-io-core-jvm",
    "kotlinx-io-bytestring-jvm",
    "kotlinx-serialization-core-jvm",
    "kotlin-stdlib",
];

pub fn run(root: &Path, update: bool) -> Result<(), String> {
    let lane = root.join("tools/parity/ktor-cookies");
    let cases = root.join("rust/crates/ehviewer-net/test_data/ktor_cookies.tsv");
    let javac_bin = jdk_tool("javac")?;
    let java_bin = jdk_tool("java")?;

    let mut cp_entries = Vec::with_capacity(ARTIFACTS.len());
    for name in ARTIFACTS {
        cp_entries.push(inputs::verified(root, name)?.1);
    }

    let jars = std::env::join_paths(&cp_entries).map_err(|e| format!("invalid classpath: {e}"))?;
    let scratch = TempDir::new("ktor-cookies-")?;
    let classes = scratch.path().join("classes");
    fs::create_dir_all(&classes)
        .map_err(|e| format!("cannot create {}: {e}", classes.display()))?;

    let mut compile = Command::new(&javac_bin);
    compile
        .arg("-cp")
        .arg(&jars)
        .arg("-d")
        .arg(&classes)
        .arg(lane.join("Oracle.java"));
    run_checked(&mut compile, "javac Oracle.java")?;

    let mut run_cp_vec: Vec<PathBuf> = vec![classes];
    run_cp_vec.extend(cp_entries);
    let run_cp =
        std::env::join_paths(&run_cp_vec).map_err(|e| format!("invalid classpath: {e}"))?;

    let output_path = scratch.path().join("cases.tsv");
    let mut run_oracle = Command::new(&java_bin);
    run_oracle
        .arg("-XX:-UsePerfData")
        .arg("-cp")
        .arg(&run_cp)
        .arg("Oracle")
        .arg(lane.join("inputs.tsv"))
        .arg(&output_path);
    run_checked(&mut run_oracle, "java Oracle")?;

    let generated = fs::read(&output_path)
        .map_err(|e| format!("cannot read {}: {e}", output_path.display()))?;
    let count = line_count(&generated).saturating_sub(1);
    if update {
        fs::write(&cases, &generated)
            .map_err(|e| format!("cannot write {}: {e}", cases.display()))?;
        println!("wrote {count} cases");
        return Ok(());
    }

    let expected = fs::read(&cases).map_err(|e| format!("cannot read {}: {e}", cases.display()))?;
    if generated != expected {
        let old_lines: BTreeSet<&[u8]> = expected
            .split(|&b| b == b'\n')
            .filter(|l| !l.is_empty())
            .collect();
        let new_lines: BTreeSet<&[u8]> = generated
            .split(|&b| b == b'\n')
            .filter(|l| !l.is_empty())
            .collect();
        let mut differing = BTreeSet::new();
        for line in old_lines.symmetric_difference(&new_lines) {
            let mut cols = line.split(|&b| b == b'\t');
            let _ = cols.next();
            if let Some(input) = cols.next() {
                differing.insert(String::from_utf8_lossy(input).into_owned());
            }
        }
        let sample: Vec<String> = differing.into_iter().take(10).collect();
        return Err(format!(
            "oracle drift: {} committed, {count} generated cases; differing inputs: {}",
            line_count(&expected).saturating_sub(1),
            sample.join(", ")
        ));
    }
    println!("Ktor cookie oracle: {count} cases match");
    Ok(())
}

fn line_count(data: &[u8]) -> usize {
    data.split(|&b| b == b'\n')
        .filter(|l| !l.is_empty())
        .count()
}
