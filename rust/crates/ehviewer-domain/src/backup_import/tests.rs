use super::*;

fn snapshot() -> ImportSnapshot {
    ImportSnapshot {
        existing: vec![],
        downloads: vec![],
        current_labels: vec![],
        labels: vec![],
    }
}
fn label(name: &str, position: i32) -> ImportLabel {
    ImportLabel {
        label: name.to_owned(),
        position,
    }
}
/// A current download without a label, added at time zero.
fn existing(gid: i64) -> ExistingDownload {
    ExistingDownload {
        gid,
        time: 0,
        labelled: false,
        visited: false,
    }
}
fn merged(snapshot: &ImportSnapshot) -> Merge {
    merge(snapshot).expect("success")
}

#[test]
fn mixed_backup_keeps_first_survivors_and_appends_new_labels() {
    let input = ImportSnapshot {
        existing: vec![existing(7)],
        downloads: vec![
            ImportDownload {
                gid: 7,
                state: 1,
                time: 0,
            },
            ImportDownload {
                gid: 2,
                state: 1,
                time: 0,
            },
            ImportDownload {
                gid: 2,
                state: 4,
                time: 0,
            },
            ImportDownload {
                gid: -9,
                state: 2,
                time: 0,
            },
            ImportDownload {
                gid: 3,
                state: i32::MIN,
                time: 0,
            },
        ],
        current_labels: vec![label("old", 9)],
        labels: vec![
            label("old", 0),
            label("first", 0),
            label("first", 7),
            label("second", -2),
        ],
    };
    assert_eq!(
        merged(&input)
            .downloads
            .iter()
            .map(|row| (row.source_index, row.gid, row.state))
            .collect::<Vec<_>>(),
        vec![(1, 2, 0), (3, -9, 0), (4, 3, i32::MIN)]
    );
    assert_eq!(
        merged(&input).labels,
        vec![
            ImportLabelAddition {
                source_index: 1,
                position: 10
            },
            ImportLabelAddition {
                source_index: 3,
                position: 11
            }
        ]
    );
}

#[test]
fn excludes_existing_gids_and_keeps_first_surviving_duplicate_without_mutation() {
    let mut input = snapshot();
    input.existing = [7, 7, i64::MIN].map(existing).into();
    input.downloads = vec![
        ImportDownload {
            gid: 7,
            state: 2,
            time: 0,
        },
        ImportDownload {
            gid: 9,
            state: 1,
            time: 0,
        },
        ImportDownload {
            gid: 9,
            state: 4,
            time: 0,
        },
        ImportDownload {
            gid: i64::MIN,
            state: 0,
            time: 0,
        },
        ImportDownload {
            gid: i64::MAX,
            state: i32::MAX,
            time: 0,
        },
    ];
    let before = input.clone();
    let result = merged(&input);
    assert_eq!(
        result.downloads,
        vec![
            ImportDownloadAddition {
                source_index: 1,
                gid: 9,
                state: 0
            },
            ImportDownloadAddition {
                source_index: 4,
                gid: i64::MAX,
                state: i32::MAX
            }
        ]
    );
    assert_eq!(input, before);
}

#[test]
fn preserves_all_nonvolatile_signed_states() {
    let mut input = snapshot();
    input.downloads = [i32::MIN, -1, 0, 1, 2, 3, 4, i32::MAX]
        .into_iter()
        .enumerate()
        .map(|(index, state)| ImportDownload {
            gid: i64::try_from(index).unwrap(),
            state,
            time: 0,
        })
        .collect();
    assert_eq!(
        merged(&input)
            .downloads
            .iter()
            .map(|row| row.state)
            .collect::<Vec<_>>(),
        vec![i32::MIN, -1, 0, 0, 0, 3, 4, i32::MAX]
    );
}

#[test]
fn appends_first_new_names_after_sparse_maximum_in_input_order() {
    let mut input = snapshot();
    input.current_labels = vec![label("old", 3), label("max", 9), label("old", -4)];
    input.labels = vec![
        label("old", 100),
        label("first", i32::MAX),
        label("first", i32::MIN),
        label("second", -5),
    ];
    let before = input.clone();
    assert_eq!(
        merged(&input).labels,
        vec![
            ImportLabelAddition {
                source_index: 1,
                position: 10
            },
            ImportLabelAddition {
                source_index: 3,
                position: 11
            }
        ]
    );
    assert_eq!(input, before);
}

#[test]
fn negative_and_empty_positions_start_at_zero_and_extreme_empty_imports_succeed() {
    let mut input = snapshot();
    assert_eq!(
        merged(&input),
        Merge {
            downloads: vec![],
            restored: vec![],
            labels: vec![]
        }
    );
    for position in [i32::MIN, -9, -1] {
        input.current_labels = vec![label("old", position)];
        input.labels = vec![label("new", i32::MAX)];
        assert_eq!(merged(&input).labels[0].position, 0);
    }
    for position in [i32::MIN, i32::MAX] {
        input.current_labels = vec![label("old", position)];
        input.labels.clear();
        assert_eq!(merged(&input).labels, [] as [_; 0]);
        input.labels.push(label("old", 0));
        assert_eq!(merged(&input).labels, [] as [_; 0]);
    }
    input.current_labels.clear();
    assert_eq!(merged(&input).labels[0].position, 0);
}

#[test]
fn overflow_is_atomic_and_last_int_position_is_allowed() {
    let mut input = snapshot();
    input.current_labels = vec![label("old", i32::MAX - 1)];
    input.labels = vec![label("new", 0)];
    assert_eq!(merged(&input).labels[0].position, i32::MAX);
    input.labels.push(label("second", 0));
    input.downloads.push(ImportDownload {
        gid: 7,
        state: 1,
        time: 0,
    });
    let before = input.clone();
    assert_eq!(merge(&input), Err(InvalidInput));
    assert_eq!(input, before);
    input.current_labels[0].position = i32::MAX;
    input.labels.truncate(1);
    assert_eq!(merge(&input), Err(InvalidInput));
}

#[test]
fn exact_equality_preserves_case_and_empty_names() {
    let mut input = snapshot();
    input.current_labels = vec![label("a", 0)];
    input.labels = vec![label("A", 0), label("", 0), label("a", 0), label("", 0)];
    assert_eq!(
        merged(&input)
            .labels
            .iter()
            .map(|row| (row.source_index, row.position))
            .collect::<Vec<_>>(),
        vec![(0, 1), (1, 2)]
    );
}

#[test]
fn only_an_unlabelled_unvisited_download_listed_after_its_backup_row_is_restored() {
    let listed = |gid, time, labelled| ExistingDownload {
        gid,
        time,
        labelled,
        visited: false,
    };
    let backup = |gid, time| ImportDownload {
        gid,
        state: 3,
        time,
    };
    let mut input = snapshot();
    input.existing = vec![
        listed(1, 50, false),
        listed(2, 50, true),
        listed(3, 50, false),
        listed(4, 50, false),
        ExistingDownload {
            visited: true,
            ..listed(6, 50, false)
        },
    ];
    input.downloads = vec![
        backup(3, 50),
        backup(2, 10),
        backup(1, 10),
        backup(1, 5),
        backup(4, 60),
        backup(5, 10),
        backup(6, 10),
    ];
    let result = merged(&input);
    assert_eq!(
        result.restored,
        vec![ImportDownloadRestore {
            source_index: 2,
            gid: 1
        }]
    );
    assert_eq!(
        result.downloads,
        vec![ImportDownloadAddition {
            source_index: 5,
            gid: 5,
            state: 3
        }]
    );
}
