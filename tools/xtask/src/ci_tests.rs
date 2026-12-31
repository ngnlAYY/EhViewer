//! Contracts of the CI workflow that no runner-less check would otherwise see.

use crate::check::CHECKS;
use crate::support::repo_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(repo_root().unwrap().join(path)).unwrap()
}

#[test]
fn the_workflow_runs_every_check_once() {
    let workflow = read(".github/workflows/ci.yml");
    let mut run: Vec<&str> = workflow
        .lines()
        .filter_map(|line| line.trim().strip_prefix("run: cargo xtask check "))
        .flat_map(str::split_whitespace)
        .filter(|word| !word.starts_with('-'))
        .collect();
    run.sort_unstable();
    let mut known: Vec<&str> = CHECKS.iter().map(|check| check.name).collect();
    known.sort_unstable();
    assert_eq!(run, known);
}

#[test]
fn the_testing_guide_lists_every_check_in_the_order_they_run() {
    let guide = read("docs/testing.md");
    let listed: Vec<&str> = guide
        .lines()
        .filter_map(|line| line.strip_prefix("| `")?.split('`').next())
        .collect();
    let known: Vec<&str> = CHECKS.iter().map(|check| check.name).collect();
    assert_eq!(listed, known);
}

/// The jobs of a workflow: each two-space key below `jobs:` and its text.
fn jobs(workflow: &str) -> Vec<(&str, String)> {
    let mut jobs: Vec<(&str, String)> = Vec::new();
    for line in workflow.lines().skip_while(|line| *line != "jobs:").skip(1) {
        match line.strip_prefix("  ").and_then(|l| l.strip_suffix(':')) {
            Some(name) if !name.starts_with(' ') => jobs.push((name, String::new())),
            _ => {
                if let Some((_, text)) = jobs.last_mut() {
                    text.push_str(line);
                    text.push('\n');
                }
            }
        }
    }
    jobs
}

/// A runner image may preset `ANDROID_NDK_HOME`, which the Cargo builds take
/// before the NDK of the version catalog.
#[test]
fn every_job_that_installs_an_ndk_builds_with_it() {
    let workflow = read(".github/workflows/ci.yml");
    let installing: Vec<_> = jobs(&workflow)
        .into_iter()
        .filter(|(_, text)| text.contains("ndk;$"))
        .collect();
    assert!(!installing.is_empty());
    for (name, text) in installing {
        assert!(
            text.contains(r#"echo "ANDROID_NDK_HOME=$ANDROID_HOME/ndk/"#),
            "job {name} installs an NDK without selecting it"
        );
    }
}
