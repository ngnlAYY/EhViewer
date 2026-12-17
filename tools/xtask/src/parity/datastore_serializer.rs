//! DataStore 1.2.1 serializer oracle parity lane (`datastore-serializer`).

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::sha256::sha256_hex;
use crate::support::{TempDir, extract_jar_entries, gradle_cache_root, jdk_tool, run_checked};

struct Artifact {
    relative: &'static str,
    sha256: &'static str,
    classes_sha256: Option<&'static str>,
}

const ARTIFACTS: &[Artifact] = &[
    Artifact {
        relative: "androidx.datastore/datastore-core-android/1.2.1/32af822bae994f6308e987ac8c9d4e507de72fc5/datastore-core.aar",
        sha256: "435edad7bcb1fbb1a2a46de7be4d6daf299479b3328ebf757ebdfe02810cbdd8",
        classes_sha256: Some("2d12ade6baf02b40b964d2e3e5d4b2107c21a85697ab10cc2a45f30720a48b07"),
    },
    Artifact {
        relative: "androidx.datastore/datastore-preferences-core-android/1.2.1/1c6a56a2802d44f6d451101eed3420488a75ca85/datastore-preferences-core.aar",
        sha256: "48c2235e576fb015f861726e79ee9474948e37da31d2c887c16ebeb46817059f",
        classes_sha256: Some("490440d7d831252293b51c700415c16dc6757323cd7353a468e0952fdda2dd14"),
    },
    Artifact {
        relative: "androidx.datastore/datastore-core-okio-jvm/1.2.1/16e01a0603ce8cf206b21a304ff1ded7a9bff1da/datastore-core-okio-jvm-1.2.1.jar",
        sha256: "7ade6239a67674834f5724428e772c4176229ed30be253ac7e52082a2907ee05",
        classes_sha256: None,
    },
    Artifact {
        relative: "androidx.datastore/datastore-preferences-proto/1.2.1/5d062b556fb45141138c3d86284bbdcbe07cc770/datastore-preferences-proto-1.2.1.jar",
        sha256: "d9bbd94f78e9a6c93308eed26b8a7ed46b1f128a19c282fe36f96804e9d7c184",
        classes_sha256: None,
    },
    Artifact {
        relative: "androidx.datastore/datastore-preferences-external-protobuf/1.2.1/200a891fd29602b4bcff8e197d243a372fb026d5/datastore-preferences-external-protobuf-1.2.1.jar",
        sha256: "4f09ba7fca2a073a5c5527a9b637582b93e262c2b6a89977c584d28cea838ebc",
        classes_sha256: None,
    },
    Artifact {
        relative: "com.squareup.okio/okio-jvm/3.17.0/a12d684ec0df9541b3869ae60a4a5257fd3613df/okio-jvm-3.17.0.jar",
        sha256: "3b13dcc3e1573047c2d507fc4f7fcb0bb0cbcd9d395da21d20e09406e2cd6a73",
        classes_sha256: None,
    },
    Artifact {
        relative: "org.jetbrains.kotlin/kotlin-stdlib/2.4.0/4e9f4b531dce5c7dee58ed2de9a8b9a763c8dc6c/kotlin-stdlib-2.4.0.jar",
        sha256: "ccb14ff83fabcb11458b798dbc9824748ccdffeec79c9aba789e6ed1cda86b1c",
        classes_sha256: None,
    },
];

pub fn run(root: &Path, update: bool) -> Result<(), String> {
    let lane = root.join("tools/parity/datastore-serializer");
    let inputs = lane.join("inputs");
    let committed = lane.join("cases.tsv");
    let cache = gradle_cache_root()?;
    let jar_bin = jdk_tool("jar")?;
    let javac_bin = jdk_tool("javac")?;
    let java_bin = jdk_tool("java")?;

    let scratch = TempDir::new("datastore-serializer-")?;
    let cp_entries = build_classpath(&cache, &jar_bin, scratch.path())?;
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

fn build_classpath(cache: &Path, jar_bin: &Path, scratch: &Path) -> Result<Vec<PathBuf>, String> {
    let mut entries = Vec::with_capacity(ARTIFACTS.len());
    for (index, artifact) in ARTIFACTS.iter().enumerate() {
        let path = cache.join(artifact.relative);
        if !path.is_file() {
            return Err(format!("missing pinned artifact: {}", artifact.relative));
        }
        let bytes = fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        if sha256_hex(&bytes) != artifact.sha256 {
            return Err(format!("artifact drift: {}", artifact.relative));
        }
        let Some(expected_classes) = artifact.classes_sha256 else {
            entries.push(path);
            continue;
        };
        let extract_dir = scratch.join(format!("aar-extract-{index}"));
        extract_jar_entries(jar_bin, &path, &["classes.jar"], &extract_dir)?;
        let classes_jar = extract_dir.join("classes.jar");
        let classes_bytes = fs::read(&classes_jar)
            .map_err(|e| format!("cannot read extracted classes.jar: {e}"))?;
        if sha256_hex(&classes_bytes) != expected_classes {
            return Err(format!("classes.jar drift: {}", artifact.relative));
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
