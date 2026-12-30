use super::*;
use crate::error::invalid;

fn invalid_text() -> Error {
    invalid(INVALID_RESPONSE)
}

#[test]
fn releases_keep_server_order_and_every_asset() {
    let json = r#"{"tag_name":"v1","body":"notes","html_url":"release","extra":1,"assets":[{"name":"z-default-arm64-v8a","url":"first"},{"name":"a-default-arm64-v8a","url":"second"}]}"#;
    let release = parse_release(json).unwrap();
    assert_eq!(release.tag_name, "v1");
    assert_eq!(release.body, "notes");
    assert_eq!(release.html_url, "release");
    assert_eq!(
        release.assets,
        [
            Asset {
                name: "z-default-arm64-v8a".into(),
                url: "first".into()
            },
            Asset {
                name: "a-default-arm64-v8a".into(),
                url: "second".into()
            },
        ]
    );
    let empty = parse_release(r#"{"tag_name":"v2","body":"","html_url":"","assets":[]}"#).unwrap();
    assert_eq!(empty.assets, [] as [_; 0]);
    let without_notes =
        parse_release(r#"{"tag_name":"v3","body":null,"html_url":"","assets":[]}"#).unwrap();
    assert_eq!(without_notes.body, "");
}

#[test]
fn workflow_runs_keep_server_order_and_full_shas() {
    let json = r#"{"workflow_runs":[{"head_sha":"abcdef0123","display_title":"first","artifacts_url":"first-url"},{"head_sha":"other","display_title":"second","artifacts_url":"second-url"}]}"#;
    let runs = parse_workflow_runs(json).unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].head_sha, "abcdef0123");
    assert_eq!(runs[0].display_title, "first");
    assert_eq!(runs[0].artifacts_url, "first-url");
    assert_eq!(runs[1].head_sha, "other");
    assert_eq!(
        parse_workflow_runs(r#"{"workflow_runs":[]}"#).unwrap(),
        [] as [_; 0]
    );
}

#[test]
fn artifacts_keep_server_order_expired_assets_and_duplicates() {
    let json = r#"{"artifacts":[{"name":"\ue000","archive_download_url":"last","expired":false},{"name":"😀","archive_download_url":"first","expired":true},{"name":"😀","archive_download_url":"duplicate"}]}"#;
    let artifacts = parse_artifacts(json).unwrap();
    let pairs: Vec<_> = artifacts
        .iter()
        .map(|artifact| {
            (
                artifact.name.as_str(),
                artifact.archive_download_url.as_str(),
            )
        })
        .collect();
    assert_eq!(
        pairs,
        [("\u{e000}", "last"), ("😀", "first"), ("😀", "duplicate")]
    );
    assert_eq!(
        parse_artifacts(r#"{"artifacts":[]}"#).unwrap(),
        [] as [_; 0]
    );
}

#[test]
fn repo_and_commits_keep_display_facts_unknown_fields_and_last_duplicate_wins() {
    assert_eq!(
        parse_repo(
            r#"{"default_branch":"ignored","default_branch":"main","token":"not-returned"}"#
        )
        .unwrap(),
        "main"
    );
    let commits = parse_comparison(
        r#"{"commits":[{"commit":{"message":"title\nbody","author":{"name":"author"},"other":null}}],"ignored":{"anything":true}}"#,
    )
    .unwrap();
    assert_eq!(commits[0].commit.message, "title\nbody");
    assert_eq!(commits[0].commit.author.name, "author");
    assert_eq!(parse_comparison(r#"{"commits":[]}"#).unwrap(), [] as [_; 0]);
}

#[test]
fn malformed_json_missing_fields_wrong_types_and_deep_ignored_data_are_redacted() {
    type Parser = fn(&str) -> Result<(), Error>;
    let parsers: [Parser; 5] = [
        |json| parse_repo(json).map(drop),
        |json| parse_release(json).map(drop),
        |json| parse_workflow_runs(json).map(drop),
        |json| parse_artifacts(json).map(drop),
        |json| parse_comparison(json).map(drop),
    ];
    for parser in parsers {
        for json in [
            "",
            "not-json-secret",
            "null",
            "[]",
            "{}",
            r#"{"default_branch":1,"assets":null,"artifacts":null,"workflow_runs":null,"commits":null}"#,
        ] {
            assert_eq!(parser(json), Err(invalid_text()));
        }
    }
    let deep = format!(
        r#"{{"default_branch":"main","ignored":{}0{}}}"#,
        "[".repeat(130),
        "]".repeat(130)
    );
    assert_eq!(parse_repo(&deep), Err(invalid_text()));
    assert_eq!(
        parse_release(
            r#"{"tag_name":"v1","body":"","html_url":"","assets":[{"name":"ok","url":"ok"},{"name":"bad"}]}"#
        )
        .map(drop),
        Err(invalid_text())
    );
}

#[test]
fn all_decoded_facts_and_raw_json_have_length_count_budgets() {
    let text = "x".repeat(MAX_TEXT + 1);
    assert_eq!(
        parse_repo(&format!(r#"{{"default_branch":"{text}"}}"#)),
        Err(invalid_text())
    );
    assert_eq!(
        parse_repo(&format!(
            r#"{{"default_branch":"main","ignored":"{}"}}"#,
            "x".repeat(MAX_JSON)
        )),
        Err(invalid_text())
    );
    for json in [
        format!(r#"{{"tag_name":"{text}","body":"","html_url":"","assets":[]}}"#),
        format!(r#"{{"tag_name":"v1","body":"{text}","html_url":"","assets":[]}}"#),
        format!(r#"{{"tag_name":"v1","body":"","html_url":"{text}","assets":[]}}"#),
        format!(
            r#"{{"tag_name":"v1","body":"","html_url":"","assets":[{{"name":"{text}","url":""}}]}}"#
        ),
        format!(
            r#"{{"tag_name":"v1","body":"","html_url":"","assets":[{{"name":"","url":"{text}"}}]}}"#
        ),
    ] {
        assert_eq!(parse_release(&json).map(drop), Err(invalid_text()));
    }
    for json in [
        format!(
            r#"{{"workflow_runs":[{{"head_sha":"{text}","display_title":"","artifacts_url":""}}]}}"#
        ),
        format!(
            r#"{{"workflow_runs":[{{"head_sha":"","display_title":"{text}","artifacts_url":""}}]}}"#
        ),
        format!(
            r#"{{"workflow_runs":[{{"head_sha":"","display_title":"","artifacts_url":"{text}"}}]}}"#
        ),
    ] {
        assert_eq!(parse_workflow_runs(&json).map(drop), Err(invalid_text()));
    }
    for json in [
        format!(r#"{{"artifacts":[{{"name":"{text}","archive_download_url":""}}]}}"#),
        format!(r#"{{"artifacts":[{{"name":"","archive_download_url":"{text}"}}]}}"#),
    ] {
        assert_eq!(parse_artifacts(&json).map(drop), Err(invalid_text()));
    }
    for json in [
        format!(r#"{{"commits":[{{"commit":{{"message":"{text}","author":{{"name":""}}}}}}]}}"#),
        format!(r#"{{"commits":[{{"commit":{{"message":"","author":{{"name":"{text}"}}}}}}]}}"#),
    ] {
        assert_eq!(parse_comparison(&json).map(drop), Err(invalid_text()));
    }
    let many = |item: &str| vec![item; MAX_ITEMS + 1].join(",");
    let release = format!(
        r#"{{"tag_name":"","body":"","html_url":"","assets":[{}]}}"#,
        many(r#"{"name":"","url":""}"#)
    );
    assert_eq!(parse_release(&release).map(drop), Err(invalid_text()));
    let runs = format!(
        r#"{{"workflow_runs":[{}]}}"#,
        many(r#"{"head_sha":"","display_title":"","artifacts_url":""}"#)
    );
    assert_eq!(parse_workflow_runs(&runs).map(drop), Err(invalid_text()));
    let artifacts = format!(
        r#"{{"artifacts":[{}]}}"#,
        many(r#"{"name":"","archive_download_url":""}"#)
    );
    assert_eq!(parse_artifacts(&artifacts).map(drop), Err(invalid_text()));
    let commits = format!(
        r#"{{"commits":[{}]}}"#,
        many(r#"{"commit":{"message":"","author":{"name":""}}}"#)
    );
    assert_eq!(parse_comparison(&commits).map(drop), Err(invalid_text()));
}
