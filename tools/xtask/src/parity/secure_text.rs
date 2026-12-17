//! Secure-text source binding and isolated rustc/clippy/coverage parity lane (`secure-text`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::json::{self, Json};
use crate::sha256::sha256_hex;
use crate::support::{TempDir, extract_jar_entries, gradle_cache_root, jdk_tool, run_checked};

const ORIGINAL_COMMIT: &str = "11c2e80c35a805be571d7fa0cdc7080082be9ae3";
const ORIGINAL_PREFIXES: &[&str] = &["app/", "core/", "gradle/", "build-logic/"];

pub fn run(root: &Path, with_coverage: bool) -> Result<(), String> {
    let fixture = root.join("tools/parity/secure-text");
    let cache = gradle_cache_root()?;
    verify(root, &cache, &fixture)?;
    println!("PASS: pinned inputs, AARs, class bytes and javap fixtures match");

    let build = root.join("build/secure-text");
    fs::create_dir_all(&build).map_err(|e| format!("cannot create {}: {e}", build.display()))?;

    let mod_rel = "rust/crates/ehviewer-text-input/src/secure_text/mod.rs";
    let test_rel = "rust/crates/ehviewer-text-input/tests/secure_text.rs";

    let mut fmt_cmd = Command::new("rustfmt");
    fmt_cmd
        .current_dir(root)
        .args(["--check", "--edition", "2024", mod_rel, test_rel]);
    run_checked(&mut fmt_cmd, "rustfmt --check")?;

    let harness = build.join("harness.rs");
    fs::write(
        &harness,
        "//! Isolated secure-text test library.\n#[path = \"../../rust/crates/ehviewer-text-input/src/secure_text/mod.rs\"]\npub mod secure_text;\n",
    )
    .map_err(|e| format!("cannot write {}: {e}", harness.display()))?;

    let flags = ["--edition=2024", "-Dmissing_docs", "-Dunsafe_code"];
    let rlib = build.join("libehviewer_text_input.rlib");
    let test_bin = build.join("tests");
    let extern_arg = format!("ehviewer_text_input={}", rlib.display());

    let mut rustc_lib = Command::new("rustc");
    rustc_lib
        .current_dir(root)
        .args(flags)
        .args(["--crate-name", "ehviewer_text_input", "--crate-type=rlib"])
        .arg(&harness)
        .arg("-o")
        .arg(&rlib);
    run_checked(&mut rustc_lib, "rustc rlib")?;

    let mut rustc_tests = Command::new("rustc");
    rustc_tests
        .current_dir(root)
        .args(flags)
        .args(["--test", test_rel, "--extern", &extern_arg])
        .arg("-o")
        .arg(&test_bin);
    run_checked(&mut rustc_tests, "rustc tests")?;

    run_checked(
        Command::new(&test_bin).current_dir(root),
        "secure-text tests",
    )?;

    let clippy_flags = ["-Dclippy::all", "-Dclippy::pedantic"];
    let clippy_bin = build.join("clippy-tests");

    let mut clippy_lib = Command::new("clippy-driver");
    clippy_lib
        .current_dir(root)
        .args(flags)
        .args(clippy_flags)
        .args(["--crate-name", "ehviewer_text_input", "--crate-type=rlib"])
        .arg(&harness)
        .arg("-o")
        .arg(&rlib);
    run_checked(&mut clippy_lib, "clippy-driver rlib")?;

    let mut clippy_tests = Command::new("clippy-driver");
    clippy_tests
        .current_dir(root)
        .args(flags)
        .args(clippy_flags)
        .args(["--test", test_rel, "--extern", &extern_arg])
        .arg("-o")
        .arg(&clippy_bin);
    run_checked(&mut clippy_tests, "clippy-driver tests")?;

    run_checked(
        Command::new(&clippy_bin).current_dir(root),
        "secure-text clippy tests",
    )?;

    if with_coverage {
        run_coverage(
            root,
            &build,
            &harness,
            &rlib,
            &extern_arg,
            mod_rel,
            test_rel,
            &flags,
        )?;
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn run_coverage(
    root: &Path,
    build: &Path,
    harness: &Path,
    rlib: &Path,
    extern_arg: &str,
    mod_rel: &str,
    test_rel: &str,
    flags: &[&str],
) -> Result<(), String> {
    let sysroot_out = run_checked(
        Command::new("rustc").args(["--print", "sysroot"]),
        "rustc --print sysroot",
    )?;
    let sysroot = String::from_utf8_lossy(&sysroot_out.stdout)
        .trim()
        .to_owned();

    let version_out = run_checked(Command::new("rustc").arg("-vV"), "rustc -vV")?;
    let version_str = String::from_utf8_lossy(&version_out.stdout);
    let host = version_str
        .lines()
        .find_map(|l| l.strip_prefix("host: "))
        .ok_or_else(|| "cannot parse host triple from rustc -vV".to_owned())?
        .trim();

    let tools_dir = PathBuf::from(sysroot)
        .join("lib/rustlib")
        .join(host)
        .join("bin");
    let llvm_profdata = tools_dir.join("llvm-profdata");
    let llvm_cov = tools_dir.join("llvm-cov");

    let cov_bin = build.join("coverage-tests");

    let mut cov_lib = Command::new("rustc");
    cov_lib
        .current_dir(root)
        .args(flags)
        .args([
            "-Cinstrument-coverage",
            "--crate-name",
            "ehviewer_text_input",
            "--crate-type=rlib",
        ])
        .arg(harness)
        .arg("-o")
        .arg(rlib);
    run_checked(&mut cov_lib, "rustc -Cinstrument-coverage rlib")?;

    let mut cov_tests = Command::new("rustc");
    cov_tests
        .current_dir(root)
        .args(flags)
        .args([
            "-Cinstrument-coverage",
            "--test",
            test_rel,
            "--extern",
            extern_arg,
        ])
        .arg("-o")
        .arg(&cov_bin);
    run_checked(&mut cov_tests, "rustc -Cinstrument-coverage tests")?;

    let profraw = build.join("owner.profraw");
    let profdata = build.join("owner.profdata");
    let mut run_cov_tests = Command::new(&cov_bin);
    run_cov_tests
        .current_dir(root)
        .env("LLVM_PROFILE_FILE", &profraw);
    run_checked(&mut run_cov_tests, "secure-text coverage-tests")?;

    let mut merge = Command::new(&llvm_profdata);
    merge
        .current_dir(root)
        .args(["merge", "-sparse"])
        .arg(&profraw)
        .arg("-o")
        .arg(&profdata);
    run_checked(&mut merge, "llvm-profdata merge")?;

    let prof_arg = format!("--instr-profile={}", profdata.display());
    let mut report = Command::new(&llvm_cov);
    report
        .current_dir(root)
        .arg("report")
        .arg(&cov_bin)
        .arg(&prof_arg)
        .arg("--ignore-filename-regex=/tests/|harness.rs");
    let report_out = run_checked(&mut report, "llvm-cov report")?;
    print!("{}", String::from_utf8_lossy(&report_out.stdout));
    fs::write(build.join("coverage-summary.txt"), &report_out.stdout)
        .map_err(|e| format!("cannot write coverage-summary.txt: {e}"))?;

    let mut export = Command::new(&llvm_cov);
    export
        .current_dir(root)
        .arg("export")
        .arg(&cov_bin)
        .arg(&prof_arg)
        .arg("--ignore-filename-regex=/tests/|harness.rs");
    let export_out = run_checked(&mut export, "llvm-cov export")?;
    fs::write(build.join("coverage.json"), &export_out.stdout)
        .map_err(|e| format!("cannot write coverage.json: {e}"))?;

    let cov_text = std::str::from_utf8(&export_out.stdout)
        .map_err(|e| format!("coverage JSON is not UTF-8: {e}"))?;
    let cov_doc = json::parse(cov_text)?;
    let files = cov_doc
        .get("data")
        .and_then(Json::as_array)
        .and_then(|d| d.first())
        .and_then(|d| d.get("files"))
        .and_then(Json::as_array)
        .ok_or_else(|| "unexpected llvm-cov JSON layout".to_owned())?;
    if files.len() != 1 {
        return Err(format!("expected 1 coverage file, found {}", files.len()));
    }
    let filename = files[0]
        .get("filename")
        .and_then(Json::as_str)
        .ok_or_else(|| "coverage record missing filename".to_owned())?;
    let actual =
        fs::canonicalize(filename).map_err(|e| format!("cannot canonicalize {filename}: {e}"))?;
    let expected = fs::canonicalize(root.join(mod_rel))
        .map_err(|e| format!("cannot canonicalize {mod_rel}: {e}"))?;
    if actual != expected {
        return Err(format!(
            "unexpected coverage owner {} (expected {})",
            actual.display(),
            expected.display()
        ));
    }
    let summary = files[0]
        .get("summary")
        .ok_or_else(|| "coverage record missing summary".to_owned())?;
    for metric in ["lines", "functions"] {
        let percent = summary
            .get(metric)
            .and_then(|m| m.get("percent"))
            .and_then(Json::as_f64)
            .ok_or_else(|| format!("missing {metric}.percent"))?;
        if percent < 95.0 {
            return Err(format!(
                "FAIL: secure-text owner {metric} coverage {percent:.2}% < 95%"
            ));
        }
    }
    println!("PASS: secure-text owner line/function coverage >=95%");
    Ok(())
}

fn read_input(root: &Path, path: &str) -> Result<Vec<u8>, String> {
    if ORIGINAL_PREFIXES.iter().any(|p| path.starts_with(p)) {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["cat-file", "blob", &format!("{ORIGINAL_COMMIT}:{path}")])
            .output()
            .map_err(|_| "secure-text evidence unavailable or malformed".to_owned())?;
        if !out.status.success() {
            return Err("secure-text evidence unavailable or malformed".to_owned());
        }
        Ok(out.stdout)
    } else {
        fs::read(root.join(path))
            .map_err(|_| "secure-text evidence unavailable or malformed".to_owned())
    }
}

fn require_digest(data: &[u8], expected: &str) -> Result<(), String> {
    if sha256_hex(data) != expected {
        return Err("secure-text source drift".to_owned());
    }
    Ok(())
}

fn has_instruction(text: &str) -> bool {
    text.lines().any(|line| {
        let trimmed = line.trim_start_matches([' ', '\t']);
        let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return false;
        }
        let after_digits = &trimmed[digits..];
        let Some(after_colon) = after_digits.strip_prefix(':') else {
            return false;
        };
        let ws = after_colon
            .bytes()
            .take_while(|b| *b == b' ' || *b == b'\t')
            .count();
        ws > 0 && after_colon.len() > ws
    })
}

pub fn select_disassembly(output: &str, sections: &Json) -> Result<String, String> {
    if matches!(sections, Json::Null) {
        if !has_instruction(output) {
            return Err("secure-text disassembly unavailable".to_owned());
        }
        return Ok(output.to_owned());
    }
    let Some(list) = sections.as_array() else {
        return Err("invalid secure-text disassembly sections".to_owned());
    };
    if list.is_empty() {
        return Err("invalid secure-text disassembly sections".to_owned());
    }
    let lines: Vec<&str> = output.split_inclusive('\n').collect();
    let mut selected = String::new();
    for section in list {
        let Some(bounds) = section.as_array() else {
            return Err("invalid secure-text disassembly section".to_owned());
        };
        if bounds.len() != 2 {
            return Err("invalid secure-text disassembly section".to_owned());
        }
        let (Some(start), Some(end)) = (bounds[0].as_i64(), bounds[1].as_i64()) else {
            return Err("invalid secure-text disassembly bounds".to_owned());
        };
        if start < 1 || end < start || (end as usize) > lines.len() {
            return Err("invalid secure-text disassembly bounds".to_owned());
        }
        let body: String = lines[(start as usize) - 1..(end as usize)].concat();
        if !has_instruction(&body) {
            return Err("secure-text section lacks disassembly".to_owned());
        }
        selected.push_str(&format!("# javap lines {start}-{end}\n{body}"));
    }
    Ok(selected)
}

pub fn verify(root: &Path, cache: &Path, fixture: &Path) -> Result<(), String> {
    let binding_bytes = fs::read_to_string(fixture.join("source-binding.json"))
        .map_err(|_| "secure-text evidence unavailable or malformed".to_owned())?;
    let binding = json::parse(&binding_bytes)
        .map_err(|_| "secure-text evidence unavailable or malformed".to_owned())?;
    if !matches!(binding, Json::Object(_))
        || binding.get("schema_version").and_then(Json::as_i64) != Some(1)
    {
        return Err("unsupported secure-text binding schema".to_owned());
    }

    let inputs = binding
        .get("inputs")
        .and_then(Json::as_array)
        .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;
    for entry in inputs {
        let path = entry
            .get("path")
            .and_then(Json::as_str)
            .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;
        let sha = entry
            .get("sha256")
            .and_then(Json::as_str)
            .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;
        require_digest(&read_input(root, path)?, sha)?;
    }

    let cases_sha = binding
        .get("cases_sha256")
        .and_then(Json::as_str)
        .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;
    let cases_bytes = fs::read(fixture.join("cases.tsv"))
        .map_err(|_| "secure-text evidence unavailable or malformed".to_owned())?;
    require_digest(&cases_bytes, cases_sha)?;

    let jar_bin = jdk_tool("jar")?;
    let javap_bin = jdk_tool("javap")?;

    let build = root.join("build/secure-text");
    let temp = TempDir::in_parent(&build, "verify-")?;
    let artifacts = binding
        .get("artifacts")
        .and_then(Json::as_array)
        .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;

    for (art_idx, artifact) in artifacts.iter().enumerate() {
        let rel = artifact
            .get("cache_relative_path")
            .and_then(Json::as_str)
            .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;
        let aar_sha = artifact
            .get("aar_sha256")
            .and_then(Json::as_str)
            .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;
        let classes_jar_sha = artifact
            .get("classes_jar_sha256")
            .and_then(Json::as_str)
            .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;

        let aar_path = cache.join(rel);
        let aar_bytes = fs::read(&aar_path)
            .map_err(|_| "secure-text evidence unavailable or malformed".to_owned())?;
        require_digest(&aar_bytes, aar_sha)?;

        let art_dir = temp.path().join(format!("art-{art_idx}"));
        extract_jar_entries(&jar_bin, &aar_path, &["classes.jar"], &art_dir)?;
        let jar_path = art_dir.join("classes.jar");
        let classes_bytes = fs::read(&jar_path)
            .map_err(|_| "secure-text evidence unavailable or malformed".to_owned())?;
        require_digest(&classes_bytes, classes_jar_sha)?;

        let classes = artifact
            .get("classes")
            .and_then(Json::as_array)
            .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;

        let class_dir = art_dir.join("classes");
        let mut class_rel_paths = Vec::with_capacity(classes.len());
        for entry in classes {
            let name = entry
                .get("class_name")
                .and_then(Json::as_str)
                .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;
            class_rel_paths.push(format!("{}.class", name.replace('.', "/")));
        }
        let refs: Vec<&str> = class_rel_paths.iter().map(String::as_str).collect();
        extract_jar_entries(&jar_bin, &jar_path, &refs, &class_dir)?;

        for (entry, rel_class) in classes.iter().zip(class_rel_paths.iter()) {
            let name = entry
                .get("class_name")
                .and_then(Json::as_str)
                .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;
            let class_sha = entry
                .get("class_sha256")
                .and_then(Json::as_str)
                .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;
            let fixture_rel = entry
                .get("fixture")
                .and_then(Json::as_str)
                .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;
            let fixture_sha = entry
                .get("fixture_sha256")
                .and_then(Json::as_str)
                .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;
            let sections = entry
                .get("sections")
                .ok_or_else(|| "secure-text evidence unavailable or malformed".to_owned())?;

            let class_bytes = fs::read(class_dir.join(rel_class))
                .map_err(|_| "secure-text evidence unavailable or malformed".to_owned())?;
            require_digest(&class_bytes, class_sha)?;

            // Validate sections before hashing/disassembly if invalid.
            let javap_out = Command::new(&javap_bin)
                .arg("-c")
                .arg("-p")
                .arg("-constants")
                .arg("-classpath")
                .arg(&jar_path)
                .arg(name)
                .stderr(Stdio::null())
                .output()
                .map_err(|_| "secure-text evidence unavailable or malformed".to_owned())?;
            if !javap_out.status.success() {
                return Err("secure-text evidence unavailable or malformed".to_owned());
            }
            let stdout = String::from_utf8(javap_out.stdout)
                .map_err(|_| "secure-text evidence unavailable or malformed".to_owned())?;
            let selected = select_disassembly(&stdout, sections)?;
            require_digest(selected.as_bytes(), fixture_sha)?;

            let committed = fs::read(fixture.join(fixture_rel))
                .map_err(|_| "secure-text evidence unavailable or malformed".to_owned())?;
            require_digest(&committed, fixture_sha)?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::{gradle_cache_root, repo_root};
    use std::io::Write;

    const DISASSEMBLY: &str = "Compiled from \"Proof.kt\"\npublic final class Proof {\n  public static void check();\n    Code:\n         0: return\n}\n";

    fn copy_dir(src: &Path, dst: &Path) {
        fs::create_dir_all(dst).unwrap();
        for entry in fs::read_dir(src).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let target = dst.join(entry.file_name());
            if path.is_dir() {
                copy_dir(&path, &target);
            } else {
                fs::copy(&path, &target).unwrap();
            }
        }
    }

    fn setup_fixture() -> (PathBuf, PathBuf, TempDir, PathBuf) {
        let root = repo_root().unwrap();
        let cache = gradle_cache_root().unwrap();
        let build = root.join("build/secure-text");
        let temp = TempDir::in_parent(&build, "test-").unwrap();
        let fixture = temp.path().join("fixture");
        copy_dir(&root.join("tools/parity/secure-text"), &fixture);
        (root, cache, temp, fixture)
    }

    fn mutate_binding(fixture: &Path, f: impl FnOnce(&mut String)) {
        let path = fixture.join("source-binding.json");
        let mut text = fs::read_to_string(&path).unwrap();
        f(&mut text);
        fs::write(path, text).unwrap();
    }

    #[test]
    fn source_hash_drift() {
        let (root, cache, _temp, fixture) = setup_fixture();
        mutate_binding(&fixture, |s| {
            *s = s.replacen(
                "d7835b59c386216e9a41c45834ea46cee3be38bd0f5c5aa03176c6394f703e2e",
                &"0".repeat(64),
                1,
            );
        });
        assert!(
            verify(&root, &cache, &fixture)
                .unwrap_err()
                .contains("secure-text")
        );
    }

    #[test]
    fn case_fixture_drift() {
        let (root, cache, _temp, fixture) = setup_fixture();
        let mut f = fs::OpenOptions::new()
            .append(true)
            .open(fixture.join("cases.tsv"))
            .unwrap();
        writeln!(f, "# changed").unwrap();
        assert!(
            verify(&root, &cache, &fixture)
                .unwrap_err()
                .contains("secure-text")
        );
    }

    #[test]
    fn cached_aar_hash_drift() {
        let (root, cache, _temp, fixture) = setup_fixture();
        mutate_binding(&fixture, |s| {
            *s = s.replacen(
                "74344537a4e46d1dd3c3319710d6950e17b3fd465c3f11f364fa75c20282d936",
                &"0".repeat(64),
                1,
            );
        });
        assert!(
            verify(&root, &cache, &fixture)
                .unwrap_err()
                .contains("secure-text")
        );
    }

    #[test]
    fn classes_jar_hash_drift() {
        let (root, cache, _temp, fixture) = setup_fixture();
        mutate_binding(&fixture, |s| {
            *s = s.replacen(
                "ebcf096aa05a1f28d83f7002f9615c7caf7c9322fe5bf6060e1cc9da7f32582d",
                &"0".repeat(64),
                1,
            );
        });
        assert!(
            verify(&root, &cache, &fixture)
                .unwrap_err()
                .contains("secure-text")
        );
    }

    #[test]
    fn individual_class_hash_drift() {
        let (root, cache, _temp, fixture) = setup_fixture();
        mutate_binding(&fixture, |s| {
            *s = s.replacen(
                "ec9df5b45ffdfe4ca5d9d831294124485d75b55c0f7570d1bb9c8aff4ac54fe9",
                &"0".repeat(64),
                1,
            );
        });
        assert!(
            verify(&root, &cache, &fixture)
                .unwrap_err()
                .contains("secure-text")
        );
    }

    #[test]
    fn bytecode_fixture_drift() {
        let (root, cache, _temp, fixture) = setup_fixture();
        fs::write(
            fixture.join("oracle/PasswordInputTransformation.javap"),
            "changed\n",
        )
        .unwrap();
        assert!(
            verify(&root, &cache, &fixture)
                .unwrap_err()
                .contains("secure-text")
        );
    }

    #[test]
    fn regenerated_javap_hash_drift() {
        let (root, cache, _temp, fixture) = setup_fixture();
        mutate_binding(&fixture, |s| {
            *s = s.replacen(
                "74abbcc0322194a8f776c8f205937876a2bdf8740c7e90b2a86484e85682e1a6",
                &"0".repeat(64),
                1,
            );
        });
        assert!(
            verify(&root, &cache, &fixture)
                .unwrap_err()
                .contains("secure-text")
        );
    }

    #[test]
    fn unknown_schema_rejected() {
        let (root, cache, _temp, fixture) = setup_fixture();
        mutate_binding(&fixture, |s| {
            *s = s.replacen(r#""schema_version": 1"#, r#""schema_version": 2"#, 1);
        });
        assert!(
            verify(&root, &cache, &fixture)
                .unwrap_err()
                .contains("secure-text")
        );
    }

    #[test]
    fn malformed_json_redacted() {
        let (root, cache, _temp, fixture) = setup_fixture();
        let sentinel = "private malformed evidence";
        fs::write(
            fixture.join("source-binding.json"),
            format!("{{\"{sentinel}"),
        )
        .unwrap();
        let err = verify(&root, &cache, &fixture).unwrap_err();
        assert!(err.contains("evidence unavailable or malformed"));
        assert!(!err.contains(sentinel));
    }

    #[test]
    fn missing_json_redacted() {
        let (root, cache, _temp, fixture) = setup_fixture();
        fs::remove_file(fixture.join("source-binding.json")).unwrap();
        let err = verify(&root, &cache, &fixture).unwrap_err();
        assert!(err.contains("evidence unavailable or malformed"));
    }

    #[test]
    fn nonobject_json_rejected() {
        let (root, cache, _temp, fixture) = setup_fixture();
        for value in ["null", "[]", "1", "true", r#""private evidence""#] {
            fs::write(fixture.join("source-binding.json"), value).unwrap();
            let err = verify(&root, &cache, &fixture).unwrap_err();
            assert!(
                err.contains("unsupported secure-text"),
                "for {value}: {err}"
            );
        }
    }

    #[test]
    fn invalid_section_rejected_before_hash_comparison() {
        let (root, cache, _temp, fixture) = setup_fixture();
        mutate_binding(&fixture, |s| {
            *s = s.replacen(r#""sections": null"#, r#""sections": []"#, 1);
        });
        assert!(
            verify(&root, &cache, &fixture)
                .unwrap_err()
                .contains("secure-text")
        );
    }

    #[test]
    fn section_selection_rejections_and_preservations() {
        for bad in [
            r#"[["5", 5]]"#,
            r#"[[5, "5"]]"#,
            r#"[[5.0, 5]]"#,
            r#"[[null, 5]]"#,
            r#"[[true, 5]]"#,
            r#"[[false, 5]]"#,
            r#"[[5, 4]]"#,
            r#"[[0, 5]]"#,
            r#"[[5, 0]]"#,
            r#"[[-1, 5]]"#,
            r#"[[5, -1]]"#,
            r#"[[5, 7]]"#,
            r#"[[7, 7]]"#,
            r#"[]"#,
            r#"[[]]"#,
            r#""3:5""#,
            r#"{}"#,
            r#"[[3]]"#,
            r#"[[3, 5, 5]]"#,
            r#"[null]"#,
            r#"[{"start": 3}]"#,
            r#"[[1, 4]]"#,
            r#"[[6, 6]]"#,
            r#"[[3, 5], [1, 2]]"#,
        ] {
            let parsed = json::parse(bad).unwrap();
            assert!(
                select_disassembly(DISASSEMBLY, &parsed)
                    .unwrap_err()
                    .contains("secure-text"),
                "expected rejection for {bad}"
            );
        }

        let root = repo_root().unwrap();
        let android = fs::read_to_string(
            root.join("tools/parity/secure-text/oracle/BasicSecureTextField_androidKt.javap"),
        )
        .unwrap();
        let oob = json::parse("[[506, 535]]").unwrap();
        assert!(
            select_disassembly(&android, &oob)
                .unwrap_err()
                .contains("disassembly bounds")
        );

        for empty_out in ["", "\n", "Compiled from Proof.kt\npublic class Proof {}\n"] {
            assert!(
                select_disassembly(empty_out, &Json::Null)
                    .unwrap_err()
                    .contains("disassembly unavailable")
            );
        }

        let valid = json::parse("[[3, 5]]").unwrap();
        assert_eq!(
            select_disassembly(DISASSEMBLY, &valid).unwrap(),
            "# javap lines 3-5\n  public static void check();\n    Code:\n         0: return\n"
        );
        assert_eq!(
            select_disassembly(DISASSEMBLY, &Json::Null).unwrap(),
            DISASSEMBLY
        );
    }
}
