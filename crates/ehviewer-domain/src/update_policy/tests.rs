use super::*;

const BUILD: Build<'static, &str> = Build {
    flavor: "default",
    abis: &["arm64-v8a"],
};

fn at(seconds: i64, nanos: u32) -> Instant {
    Instant { seconds, nanos }
}

fn due(now: Instant, last: i64, days: i32, force: bool) -> bool {
    check_due(now, last, days, force).unwrap()
}

#[test]
fn clock_preserves_force_zero_interval_strict_boundary_regression_and_saturation() {
    assert!(!due(at(0, 0), 0, 0, false));
    assert!(due(at(0, 0), 0, 0, true));
    assert!(!due(at(86_400, 0), 0, 1, false));
    assert!(due(at(86_400, 1), 0, 1, false));
    assert!(!due(at(-1, 1), 0, 1, false));
    assert!(due(at(-1, 1), 0, -1, false));
    for last in [i64::MAX, MAX_SECOND] {
        assert!(!due(at(MAX_SECOND, 999_999_999), last, i32::MAX, false));
    }
    assert!(!due(at(MIN_SECOND, 0), i64::MIN, i32::MIN, false));
    assert!(due(at(MIN_SECOND, 1), i64::MIN, i32::MIN, false));
    assert!(!due(
        at(MAX_SECOND - 86_400, 999_999_999),
        i64::MAX,
        -1,
        false
    ));
    assert!(due(
        at(MAX_SECOND - 86_400 + 1, 999_999_999),
        i64::MAX,
        -1,
        false
    ));
}

#[test]
fn clock_outside_the_supported_instants_is_rejected() {
    for now in [
        at(0, 1_000_000_000),
        at(MIN_SECOND - 1, 0),
        at(MAX_SECOND + 1, 0),
    ] {
        assert_eq!(check_due(now, 0, 1, false), Err(Error::InvalidClock));
    }
}

#[test]
fn abi_only_uses_first_supported_entry_and_case_sensitive_substrings() {
    for abi in ["arm64-v8a", "x86_64", "armeabi-v7a", "x86", "unknown", ""] {
        let abis = [abi, "arm64-v8a"];
        let mut build = Build {
            flavor: "default",
            abis: &abis[..],
        };
        let binary_abi = if matches!(abi, "arm64-v8a" | "x86_64" | "armeabi-v7a") {
            abi
        } else {
            "universal"
        };
        assert!(build.matches(&format!("prefix-default-{binary_abi}-suffix")));
        assert!(!build.matches(&format!("Default-{binary_abi}")));
        build.flavor = "";
        assert!(build.matches(&format!("Default-{binary_abi}")));
    }
    let none: [&str; 0] = [];
    let build = Build {
        flavor: "default",
        abis: &none[..],
    };
    assert!(build.matches("default-universal"));
    let unknown_first = Build {
        flavor: "default",
        abis: &["unknown", "arm64-v8a"][..],
    };
    assert!(!unknown_first.matches("default-arm64-v8a"));
}

#[test]
fn selections_preserve_source_order_stable_utf16_sort_and_first_item_fallback() {
    let names = ["z-default-arm64-v8a", "a-default-arm64-v8a"];
    assert_eq!(select_release(&names, &BUILD), Ok(0));
    assert_eq!(select_artifact(&names, &BUILD), Ok(1));
    let missing = Build {
        flavor: "missing",
        abis: &["arm64-v8a"],
    };
    assert_eq!(select_artifact(&names, &missing), Ok(1));
    assert_eq!(select_release(&names, &missing), Ok(0));

    let units = ["\u{e000}", "😀", "😀", "a"];
    assert_eq!(artifact_order(&units), Ok(vec![3, 1, 2, 0]));
    assert_eq!(release_order(units.len()), Ok(vec![0, 1, 2, 3]));
    assert_eq!(select_workflow(units.len()), Ok(0));
}

#[test]
fn custom_predicates_require_continuous_lazy_prefix_and_terminal_true_or_full_false() {
    let order = artifact_order(&["z", "a", "m"]).unwrap();
    for (observed, index) in [
        (vec![true], 1),
        (vec![false, true], 2),
        (vec![false, false, true], 0),
        (vec![false, false, false], 1),
    ] {
        assert_eq!(select_observed(&order, &observed), Ok(index));
    }
    for observed in [
        vec![],
        vec![false],
        vec![true, false],
        vec![true, true],
        vec![false; 4],
    ] {
        assert_eq!(
            select_observed(&order, &observed),
            Err(Error::InvalidObservations)
        );
    }
}

#[test]
fn comparisons_are_string_inequality_with_utf16_sha_take_seven() {
    for (current, latest, comparison) in [
        ("v2", "v1", Comparison::Candidate),
        ("", "", Comparison::NoUpdate),
        ("1", "1", Comparison::NoUpdate),
        ("v1", "1", Comparison::Candidate),
    ] {
        assert_eq!(compare_release(current, latest), comparison);
    }
    for (current, latest, comparison) in [
        ("abcdef0", "abcdef012345", Comparison::NoUpdate),
        ("abc", "abc", Comparison::NoUpdate),
        ("", "", Comparison::NoUpdate),
        ("abcdef01", "abcdef012345", Comparison::Candidate),
        ("123456", "123456😀", Comparison::Candidate),
        ("123456😀", "123456😀", Comparison::Candidate),
    ] {
        assert_eq!(compare_workflow(current, latest), comparison);
    }
}

#[test]
fn empty_lists_report_their_own_errors_and_never_become_no_update() {
    let none: [&str; 0] = [];
    assert_eq!(select_release(&none, &BUILD), Err(Error::EmptyRelease));
    assert_eq!(release_order(0), Err(Error::EmptyRelease));
    assert_eq!(select_artifact(&none, &BUILD), Err(Error::EmptyArtifacts));
    assert_eq!(artifact_order(&none), Err(Error::EmptyArtifacts));
    assert_eq!(select_workflow(0), Err(Error::EmptyWorkflows));
}

#[test]
fn every_error_has_its_own_message() {
    let messages: Vec<String> = [
        Error::InvalidClock,
        Error::InvalidObservations,
        Error::EmptyRelease,
        Error::EmptyArtifacts,
        Error::EmptyWorkflows,
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(
        messages,
        [
            "Invalid update clock",
            "Invalid update predicate observations",
            "No update release assets available",
            "No update workflow artifacts available",
            "No successful update workflow runs available",
        ]
    );
}
