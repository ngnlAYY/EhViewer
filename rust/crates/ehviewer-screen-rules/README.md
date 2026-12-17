# ehviewer-screen-rules

Stateless screen decision rules and shell state machines for `EhViewer`.
Depends on `ehviewer-domain` (for shared contracts, catalog/gallery rules, and
`destination` / `system_bars`) and `serde`; has no UI, filesystem, or network
access.

## Modules

- `shell`: application shell (`state`, `model`, `startup`, `back`, `clipboard`,
  `drawer`, `intent`, `snackbar`, `window`), plus `web_view_sign_in`,
  `image_limits`, `common_operations`, and `page_actions`.
- `lists`: `gallery_list`, `list_paging`, `list_pull`, `list_selection`,
  `quick_searches`, `search_bar`, `image_search`, `favorites`, `history`,
  and `download`.
- `gallery`: `gallery_detail`, `gallery_detail_body`, `gallery_transfers`,
  `gallery_comments`, `progress`, and `reader`.
- `settings`: `about`, `advanced`, `eh_settings`, `filter`, `privacy`, and
  `security`.

## Checks

Run `cargo test -p ehviewer-screen-rules`. All unit tests are offline and
deterministic.
