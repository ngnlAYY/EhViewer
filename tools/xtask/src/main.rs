//! Workspace task runner (`cargo xtask`) for Rust gates and JVM parity lanes.

mod check;
#[cfg(test)]
mod ci_tests;
mod coverage;
mod docs;
mod json;
mod layout;
mod licenses;
mod names;
mod notices;
mod parity;
mod patches;
mod sha256;
mod support;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    match dispatch() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn dispatch() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let root = support::repo_root()?;
    match args.first().map(String::as_str) {
        Some("check") => check::run(&root, &args[1..]),
        Some("layout") => {
            if args.len() > 1 {
                return Err("usage: cargo xtask layout".to_owned());
            }
            layout::run(&root)?;
            patches::run(&root)
        }
        Some("names") => {
            if args.len() > 1 {
                return Err("usage: cargo xtask names".to_owned());
            }
            names::run(&root)
        }
        Some("docs") => {
            let update = match args.get(1).map(String::as_str) {
                None => false,
                Some("--update") if args.len() == 2 => true,
                _ => return Err("usage: cargo xtask docs [--update]".to_owned()),
            };
            docs::run(&root, update)
        }
        Some("licenses") => {
            let check_only = match args.get(1).map(String::as_str) {
                None => false,
                Some("--check") if args.len() == 2 => true,
                _ => return Err("usage: cargo xtask licenses [--check]".to_owned()),
            };
            licenses::run(&root, check_only)
        }
        Some("coverage") => {
            let mut run_cov = false;
            let mut report: Option<PathBuf> = None;
            for arg in &args[1..] {
                if arg == "--run" {
                    run_cov = true;
                } else if arg.starts_with('-') || report.is_some() {
                    return Err("usage: cargo xtask coverage [--run] [report.json]".to_owned());
                } else {
                    report = Some(PathBuf::from(arg));
                }
            }
            coverage::run(&root, run_cov, report.as_deref())
        }
        Some("parity") => {
            let Some(lane) = args.get(1) else {
                return Err("usage: cargo xtask parity <lane> [--update]".to_owned());
            };
            parity::run(&root, lane, &args[2..])
        }
        _ => Err(
            "usage: cargo xtask <check [--list | [--all-abis] [<check>...]]|layout|names|docs [--update]|licenses [--check]|coverage [--run] [report.json]|parity <lane> [--update]>"
                .to_owned(),
        ),
    }
}
