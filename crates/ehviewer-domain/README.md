# ehviewer-domain

The application's rules as plain Rust: shared types, pure state machines and
planners. No UI toolkit, platform API, filesystem, network or credentials; the
other crates depend on this one, never the reverse.

## Modules

- `contracts`: the page and detail values the network parsers return.
- `screen`: one stateless step module per screen; `screen::shell` is the
  application shell (start destination, intents, drawer and side sheet,
  snackbars, clipboard check, startup checks, window size classes, system
  bars, Back precedence).
- Downloads: `download` (queue and progress), `download_catalog`,
  `download_metadata`, `download_startup`, `comic_info`, `comic_info_policy`,
  `spider_info` (the download metadata file), `download_files` (page file
  names, URL hash, archive page selection), `thumbnail_flow`,
  `transfer_speed`.
- Reader: `reader` (page scheduling and image fetch), `reader_policy`,
  `reader_navigation` (open source, reading mode, taps, keys), `preview_tokens`.
- Entries: `entry_actions` (download partition and default label, favourite
  entry and menu rows), `favorite_batch` (delete and move across stores).
- Session: `session` (lifecycle plans, sign-in follow-up, failure
  classification).
- Reader options: `reader_options` (the stored orientation with its platform
  value, the tap inversion).
- Library: `library`, `backup_import`, `label_rules`, `list_order`,
  `quick_search`, `storage_rules`.
- Catalog and settings: `gallery_filter`, `gallery_rules` (categories and their badge colors),
  `gallery_enrichment`, `catalog_state`, `search`, `daily`, `settings`
  (startup repairs, `settings::catalog`: every stored setting's key and default,
  `settings::language`: the stored application language), `update_policy`.
- Gallery display: `gallery_actions` (comment and tag menus, vote feedback,
  comment anchors), `comment_display` (comment links, image sizes),
  `display_rules` (rating buckets, archive labels, download sort flags),
  `preview_paging` (detail preview windows).
- Text and files: `bbcode` (the export, the edit plan and the styled text of
  a draft), `text_spans`, `file_rules` (file names, the
  archive download name and path), `readable_time` (time ago, spans, dates).

Rule violations in the input are reported as `InvalidInput` or a
module-specific error enum.

## Tests

Unit tests sit beside each module in `tests.rs`. They are offline and
deterministic. Fixture tables used by tests live in `test_data/` next to the
module that reads them. Every coverage owner needs 95% line and function
coverage (`scripts/check_coverage.py`).
