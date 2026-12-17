//! Ktor 3.5.0 cookie codec oracle parity lane (`ktor-cookies`).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::sha256::sha256_hex;
use crate::support::{TempDir, gradle_cache_root, jdk_tool, run_checked};

const ARTIFACTS: &[(&str, &str)] = &[
    (
        "io.ktor/ktor-http-jvm/3.5.0/fa0ea5826b757e0cb3245acb6367c46211bfe33b/ktor-http-jvm-3.5.0.jar",
        "2babac355de364c473b27b060d1c810fc2f83ed6e44822eabc6c3f46adf155a3",
    ),
    (
        "io.ktor/ktor-utils-jvm/3.5.0/1f08480b0d2c5effd77efd84dc2ca71332fdd09/ktor-utils-jvm-3.5.0.jar",
        "214200f074afe9d4b915d347397b5c1f768fbdd10ead7192e8adfd662dd4a72f",
    ),
    (
        "io.ktor/ktor-io-jvm/3.5.0/2e0a1d6b645dd541c6ce2c2ee6f7fc9631f45484/ktor-io-jvm-3.5.0.jar",
        "ca9f9443479204fe97a00bd53bc3dee5b0514c1a088e9df1e0e4d4ccfc605e51",
    ),
    (
        "org.jetbrains.kotlinx/kotlinx-io-core-jvm/0.9.0/7f7536f8f057ffc7f79375714e9730c4b8bdd7c9/kotlinx-io-core-jvm-0.9.0.jar",
        "338872148faa4a44acc9bfa91343813d51784e8d47f005ad4406647297f85041",
    ),
    (
        "org.jetbrains.kotlinx/kotlinx-io-bytestring-jvm/0.9.0/e73a7915234a8ea7954f32b715ef8e42b02f66a3/kotlinx-io-bytestring-jvm-0.9.0.jar",
        "43a8c9d7c5460622c4ffe7e7c9443736af1a69183316b532de78a9aafa86b636",
    ),
    (
        "org.jetbrains.kotlinx/kotlinx-serialization-core-jvm/1.11.0/c1905c9bf7452b045d5af9248835abe64ddad6bf/kotlinx-serialization-core-jvm-1.11.0.jar",
        "f4a801c647d4351327cd9e1ac4113e2be9ea37a64ab0abae269c25a52e28f35d",
    ),
    (
        "org.jetbrains.kotlin/kotlin-stdlib/2.4.0/4e9f4b531dce5c7dee58ed2de9a8b9a763c8dc6c/kotlin-stdlib-2.4.0.jar",
        "ccb14ff83fabcb11458b798dbc9824748ccdffeec79c9aba789e6ed1cda86b1c",
    ),
];

pub fn run(root: &Path, update: bool) -> Result<(), String> {
    let lane = root.join("tools/parity/ktor-cookies");
    let cases = root.join("rust/crates/ehviewer-net/test_data/ktor_cookies.tsv");
    let cache = gradle_cache_root()?;
    let javac_bin = jdk_tool("javac")?;
    let java_bin = jdk_tool("java")?;

    let mut cp_entries = Vec::with_capacity(ARTIFACTS.len());
    for (relative, digest) in ARTIFACTS {
        let artifact = cache.join(relative);
        if !artifact.is_file() {
            return Err(format!("missing pinned artifact: {relative}"));
        }
        let bytes =
            fs::read(&artifact).map_err(|e| format!("cannot read {}: {e}", artifact.display()))?;
        if sha256_hex(&bytes) != *digest {
            return Err(format!("artifact drift: {relative}"));
        }
        cp_entries.push(artifact);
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
