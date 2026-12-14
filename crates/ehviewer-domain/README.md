# ehviewer-domain

The application's rules as plain Rust: versioned contracts, pure state machines
and planners. No UI toolkit, platform API, filesystem, network or credentials;
adapters depend on this crate, never the reverse.

## Modules

- Contracts and failures: `contracts` (versioned DTOs and typed domain
  failures), `settings` (portable repair rules), `session` (sanitized
  lifecycle plans and response classification without cookies, credentials or
  bodies).
- Galleries and lists: `gallery_rules`, `gallery_filter`, `gallery_actions`,
  `gallery_enrichment`, `entry_actions`, `list_order`, `label_rules`,
  `favorite_batch`, `quick_search`, `search`, `catalog_state`,
  `comment_display`, `bbcode`, `text_spans`, `display_rules`,
  `thumbnail_flow`, `preview_paging`, `spider_info`.
- Downloads and files: `download` (queue state machine), `download_catalog`,
  `download_files`, `download_metadata`, `download_startup`,
  `transfer_speed`, `file_rules`, `storage_rules`, `library`,
  `backup_import`, `comic_info`, `comic_info_policy`.
- Reader: `reader` (page scheduling and image-fetch transitions),
  `reader_navigation`, `reader_policy`.
- Other: `daily` (daily-check eligibility), `update_policy`.
- `screen`: one stateless step module per original screen. Each takes a
  versioned request (an action plus the facts it reads) and answers the
  effects the screen runs, in CBOR. The wire tables in `test_data/` record
  the answer to every request the original screen could send.

## Evidence and gates

Unit tests live beside each module (`<module>/tests.rs`); integration tests in
`tests/`; offline fixtures in `test_data/` and the repository's
`test_data/`. Each owner has an independent 95% line and function gate in
`scripts/check_*_coverage.py`.
