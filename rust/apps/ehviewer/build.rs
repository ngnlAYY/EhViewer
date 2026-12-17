//! Embeds the commit the application is built from.
//!
//! `EHVIEWER_COMMIT_SHA` (seven hexadecimal digits) and `EHVIEWER_COMMIT_TIME`
//! (epoch seconds) come from the environment when it sets them and from the
//! checkout's `HEAD` commit otherwise; a build outside a checkout embeds
//! neither.

use std::process::Command;

fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn embed(name: &str, arguments: &[&str]) {
    println!("cargo:rerun-if-env-changed={name}");
    let value = std::env::var(name).ok().or_else(|| git(arguments));
    if let Some(value) = value {
        println!("cargo:rustc-env={name}={value}");
    }
}

fn main() {
    if let Some(log) = git(&["rev-parse", "--git-path", "logs/HEAD"]) {
        println!("cargo:rerun-if-changed={log}");
    }
    embed("EHVIEWER_COMMIT_SHA", &["rev-parse", "--short=7", "HEAD"]);
    embed("EHVIEWER_COMMIT_TIME", &["log", "-1", "--format=%ct"]);
}
