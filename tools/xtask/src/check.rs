//! The checks of a commit, by name: what `cargo xtask check` runs, on a
//! workstation and in the CI workflow.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use crate::{coverage, docs, layout, licenses, names, parity, patches};

const USAGE: &str = "usage: cargo xtask check [--list | [--all-abis] [<check>...]]";

pub struct Check {
    pub name: &'static str,
    /// What it covers, for `--list`.
    about: &'static str,
    run: fn(&Context<'_>) -> Result<(), String>,
}

/// Each check runs alone: it fetches or writes the inputs it needs.
pub const CHECKS: &[Check] = &[
    Check {
        name: "format",
        about: "rustfmt",
        run: |context| {
            context.commands(&[
                "cargo fmt --all -- --check",
                "cargo fmt --manifest-path tools/xtask/Cargo.toml -- --check",
            ])
        },
    },
    Check {
        name: "layout",
        about: "source layout and the patched crates",
        run: |context| {
            layout::run(context.root)?;
            patches::run(context.root)
        },
    },
    Check {
        name: "names",
        about: "module, type and test names",
        run: |context| names::run(context.root),
    },
    Check {
        name: "docs",
        about: "links and translations of the documents",
        run: |context| docs::run(context.root, false),
    },
    Check {
        name: "licenses",
        about: "license list and texts of the linked crates",
        run: |context| licenses::run(context.root, true),
    },
    Check {
        name: "tools",
        about: "Clippy and tests of xtask, tests of the parity tools",
        run: |context| {
            context.commands(&[
                "cargo clippy --locked --all-targets --manifest-path tools/xtask/Cargo.toml \
                 --target-dir target/xtask -- -D warnings",
                "cargo test --locked --manifest-path tools/xtask/Cargo.toml --target-dir target/xtask",
                "python3 -B -m unittest discover -s tools/parity/tests",
            ])
        },
    },
    Check {
        name: "clippy",
        about: "Clippy for the host",
        run: |context| {
            context.commands(&[
                "cargo clippy --locked --workspace --all-targets --all-features -- -D warnings",
            ])
        },
    },
    Check {
        name: "clippy-android",
        about: "Clippy for Android, with the compilers of the NDK",
        run: clippy_android,
    },
    Check {
        name: "rustdoc",
        about: "documentation of the crates",
        run: |context| {
            let mut command =
                context.command("cargo doc --locked --workspace --all-features --no-deps");
            finish(command.env("RUSTDOCFLAGS", "-D warnings"))
        },
    },
    Check {
        name: "test",
        about: "Rust unit and integration tests",
        run: |context| {
            context.lanes(&["fetch", "jvm-utf8"])?;
            context.commands(&["cargo test --locked --workspace --all-features"])
        },
    },
    Check {
        name: "parity",
        about: "parity lanes against the original application",
        run: |context| {
            context.lanes(&["fetch", "datastore-serializer", "ktor-cookies"])?;
            context.commands(&[
                // The icu-like lane reads SQLite's source from Cargo's registry.
                "cargo fetch --locked --target aarch64-linux-android",
                "bash tools/parity/database-schema/verify.sh",
                "python3 -B tools/parity/icu-like/verify.py",
                "python3 -B tools/parity/java-regex/verify.py",
                "python3 -I tools/parity/room-paging/verify.py",
                "python3 -I tools/parity/room-delegate/export.py --check",
                "python3 -I tools/parity/room-migrations/export.py --check",
            ])
        },
    },
    Check {
        name: "coverage",
        about: "coverage of every Rust source file",
        run: |context| {
            context.lanes(&["fetch", "jvm-utf8"])?;
            coverage::run(context.root, true, None)
        },
    },
    Check {
        name: "build-logic",
        about: "tests of the Gradle plugins",
        run: |context| {
            context.commands(&["./gradlew --no-daemon --max-workers=2 -p gradle/build-logic test"])
        },
    },
    Check {
        name: "client",
        about: "Kotlin format, tests and coverage, and the debug APK",
        run: |context| {
            let abis: Vec<&str> = context.abis.iter().map(|abi| abi.name).collect();
            let mut command = context.command(
                "./gradlew --no-daemon --max-workers=2 spotlessCheck \
                 :android:testDebugUnitTest checkKotlinCoverage assembleDebug",
            );
            finish(command.arg(format!("-PnativeAbis={}", abis.join(","))))
        },
    },
];

struct Abi {
    name: &'static str,
    target: &'static str,
    /// The prefix of the NDK's compilers for it.
    compiler: &'static str,
}

const ABIS: [Abi; 3] = [
    Abi {
        name: "arm64-v8a",
        target: "aarch64-linux-android",
        compiler: "aarch64-linux-android",
    },
    Abi {
        name: "x86_64",
        target: "x86_64-linux-android",
        compiler: "x86_64-linux-android",
    },
    Abi {
        name: "armeabi-v7a",
        target: "armv7-linux-androideabi",
        compiler: "armv7a-linux-androideabi",
    },
];

struct Context<'root> {
    root: &'root Path,
    abis: &'static [Abi],
}

impl Context<'_> {
    /// The command of a line whose words hold no spaces, run in the root.
    fn command(&self, line: &str) -> Command {
        let mut words = line.split_whitespace();
        let program = words.next().unwrap_or_default();
        let mut command = match program.strip_prefix("./") {
            Some(script) => Command::new(self.root.join(script)),
            None => Command::new(program),
        };
        command.args(words).current_dir(self.root);
        command
    }

    fn commands(&self, lines: &[&str]) -> Result<(), String> {
        lines
            .iter()
            .try_for_each(|line| finish(&mut self.command(line)))
    }

    fn lanes(&self, lanes: &[&str]) -> Result<(), String> {
        lanes
            .iter()
            .try_for_each(|lane| parity::run(self.root, lane, &[]))
    }
}

pub fn run(root: &Path, args: &[String]) -> Result<(), String> {
    if args == ["--list"] {
        for check in CHECKS {
            println!("{:<15} {}", check.name, check.about);
        }
        return Ok(());
    }
    let (flags, wanted): (Vec<&str>, Vec<&str>) = args
        .iter()
        .map(String::as_str)
        .partition(|arg| arg.starts_with('-'));
    if flags.iter().any(|flag| *flag != "--all-abis") {
        return Err(USAGE.to_owned());
    }
    let abis = if flags.is_empty() { &ABIS[..1] } else { &ABIS };
    run_all(&select(&wanted)?, &Context { root, abis })
}

/// The checks called `wanted`, in the order of [`CHECKS`]; all without a name.
fn select(wanted: &[&str]) -> Result<Vec<&'static Check>, String> {
    if let Some(unknown) = wanted
        .iter()
        .find(|name| CHECKS.iter().all(|check| check.name != **name))
    {
        let known: Vec<&str> = CHECKS.iter().map(|check| check.name).collect();
        return Err(format!(
            "unknown check {unknown:?}; expected one of: {}\n{USAGE}",
            known.join(", ")
        ));
    }
    Ok(CHECKS
        .iter()
        .filter(|check| wanted.is_empty() || wanted.contains(&check.name))
        .collect())
}

/// Runs every check, also after one failed.
fn run_all(checks: &[&Check], context: &Context<'_>) -> Result<(), String> {
    let mut failed = Vec::new();
    for check in checks {
        eprintln!("== {}", check.name);
        let start = Instant::now();
        let result = (check.run)(context);
        let seconds = start.elapsed().as_secs();
        match result {
            Ok(()) => eprintln!("== {} passed in {seconds} s", check.name),
            Err(error) => {
                eprintln!("{error}\n== {} failed in {seconds} s", check.name);
                failed.push(check.name);
            }
        }
    }
    if failed.is_empty() {
        return Ok(());
    }
    let names = failed.join(" ");
    let flag = if context.abis.len() > 1 {
        "--all-abis "
    } else {
        ""
    };
    Err(format!(
        "{} of {} checks failed; run them again with: cargo xtask check {flag}{names}",
        failed.len(),
        checks.len()
    ))
}

/// Runs `command` with the output of this process.
fn finish(command: &mut Command) -> Result<(), String> {
    let line = std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(|word| word.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ");
    eprintln!("$ {line}");
    let status = command
        .status()
        .map_err(|e| format!("cannot run {line}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{line}: {status}"))
    }
}

fn clippy_android(context: &Context<'_>) -> Result<(), String> {
    let compilers = ndk(context.root)?;
    let floor = version(context.root, "min-sdk")?;
    context.abis.iter().try_for_each(|abi| {
        let mut command =
            context.command("cargo clippy --locked --workspace --all-targets --all-features");
        command
            .args(["--target", abi.target, "--", "-D", "warnings"])
            .envs(compiler_variables(abi, &compilers, &floor));
        finish(&mut command)
    })
}

/// What Cargo and the `cc` crate read to build the C code and link for `abi`.
fn compiler_variables(abi: &Abi, compilers: &Path, floor: &str) -> [(String, PathBuf); 4] {
    let key = abi.target.replace('-', "_");
    let clang = compilers.join(format!("{}{floor}-clang", abi.compiler));
    let linker = format!("CARGO_TARGET_{}_LINKER", key.to_uppercase());
    [
        (
            format!("CXX_{key}"),
            compilers.join(format!("{}{floor}-clang++", abi.compiler)),
        ),
        (format!("AR_{key}"), compilers.join("llvm-ar")),
        (format!("CC_{key}"), clang.clone()),
        (linker, clang),
    ]
}

/// The compilers of the NDK the Gradle build takes: that of `ANDROID_NDK_HOME`,
/// or the version of the catalog in the SDK.
fn ndk(root: &Path) -> Result<PathBuf, String> {
    let home = match env::var_os("ANDROID_NDK_HOME") {
        Some(home) => PathBuf::from(home),
        None => sdk(root)?.join("ndk").join(version(root, "ndk")?),
    };
    let hosts = home.join("toolchains/llvm/prebuilt");
    // The one directory is named after the host.
    fs::read_dir(&hosts)
        .ok()
        .and_then(|mut entries| entries.next())
        .and_then(Result::ok)
        .map(|host| host.path().join("bin"))
        .ok_or_else(|| format!("no NDK compilers in {}", hosts.display()))
}

/// The Android SDK of `local.properties`, or else of the environment.
fn sdk(root: &Path) -> Result<PathBuf, String> {
    let properties = fs::read_to_string(root.join("local.properties")).unwrap_or_default();
    properties
        .lines()
        .find_map(|line| line.trim().strip_prefix("sdk.dir="))
        .map(PathBuf::from)
        .or_else(|| {
            let variables = ["ANDROID_HOME", "ANDROID_SDK_ROOT"];
            variables
                .into_iter()
                .find_map(env::var_os)
                .map(PathBuf::from)
        })
        .ok_or_else(|| {
            "no Android SDK: set ANDROID_HOME, or sdk.dir in local.properties".to_owned()
        })
}

/// The version called `name` in the Gradle catalog.
fn version(root: &Path, name: &str) -> Result<String, String> {
    let path = root.join("gradle/libs.versions.toml");
    let catalog =
        fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    catalog
        .lines()
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| key.trim() == name)
        .map(|(_, value)| value.trim().trim_matches('"').to_owned())
        .ok_or_else(|| format!("no version {name} in {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::TempDir;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    fn names_of(checks: &[&Check]) -> Vec<&'static str> {
        checks.iter().map(|check| check.name).collect()
    }

    #[test]
    fn checks_run_once_in_their_own_order() {
        let chosen = select(&["clippy", "format", "clippy"]).unwrap();
        assert_eq!(names_of(&chosen), ["format", "clippy"]);
        assert_eq!(select(&[]).unwrap().len(), CHECKS.len());
    }

    #[test]
    fn unknown_names_and_flags_are_refused() {
        let root = Path::new("/nonexistent");
        for words in [&["--all"][..], &["--list", "format"], &["-l"]] {
            assert_eq!(run(root, &args(words)).unwrap_err(), USAGE);
        }
        let error = run(root, &args(&["format", "fmt"])).unwrap_err();
        assert!(error.starts_with("unknown check \"fmt\""), "{error}");
        run(root, &args(&["--list"])).unwrap();
    }

    #[test]
    fn a_failed_check_does_not_stop_the_next_and_is_named_at_the_end() {
        let fails = Check {
            name: "fails",
            about: "",
            run: |context| context.commands(&["false", "touch not-reached"]),
        };
        let writes = Check {
            name: "writes",
            about: "",
            run: |context| context.commands(&["touch reached"]),
        };
        let dir = TempDir::new("xtask-check-").unwrap();
        let context = Context {
            root: dir.path(),
            abis: &ABIS[..1],
        };
        run_all(&[&writes], &context).unwrap();
        fs::remove_file(dir.path().join("reached")).unwrap();
        let error = run_all(&[&fails, &writes], &context).unwrap_err();
        assert_eq!(
            error,
            "1 of 2 checks failed; run them again with: cargo xtask check fails"
        );
        let every_abi = Context {
            root: dir.path(),
            abis: &ABIS,
        };
        let error = run_all(&[&fails], &every_abi).unwrap_err();
        assert!(
            error.ends_with("cargo xtask check --all-abis fails"),
            "{error}"
        );
        assert!(dir.path().join("reached").is_file());
        assert!(!dir.path().join("not-reached").exists());
        assert!(context.commands(&["./missing"]).is_err());
    }

    #[test]
    fn the_compilers_of_an_abi_are_those_of_the_lowest_android_version() {
        let variables = compiler_variables(&ABIS[2], Path::new("/ndk"), "26");
        let named: Vec<(&str, &str)> = variables
            .iter()
            .map(|(name, path)| (name.as_str(), path.to_str().unwrap()))
            .collect();
        let clang = "/ndk/armv7a-linux-androideabi26-clang";
        assert_eq!(
            named,
            [
                (
                    "CXX_armv7_linux_androideabi",
                    "/ndk/armv7a-linux-androideabi26-clang++"
                ),
                ("AR_armv7_linux_androideabi", "/ndk/llvm-ar"),
                ("CC_armv7_linux_androideabi", clang),
                ("CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER", clang),
            ]
        );
    }

    #[test]
    fn the_sdk_and_its_versions_come_from_the_files_gradle_reads() {
        let dir = TempDir::new("xtask-check-").unwrap();
        assert!(version(dir.path(), "ndk").is_err());
        fs::create_dir(dir.path().join("gradle")).unwrap();
        fs::write(
            dir.path().join("gradle/libs.versions.toml"),
            "[versions]\n# why\nmin-sdk = \"26\"\nndk = \"30.0.1\"\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("local.properties"),
            "# mine\nsdk.dir=/sdk\n",
        )
        .unwrap();
        assert_eq!(version(dir.path(), "ndk").unwrap(), "30.0.1");
        assert!(version(dir.path(), "agp").is_err());
        assert_eq!(sdk(dir.path()).unwrap(), Path::new("/sdk"));
    }
}
