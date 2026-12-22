//! Contracts of the CI workflow that no runner-less check would otherwise see.

use crate::support::repo_root;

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
    let path = repo_root().unwrap().join(".github/workflows/ci.yml");
    let workflow = std::fs::read_to_string(path).unwrap();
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
