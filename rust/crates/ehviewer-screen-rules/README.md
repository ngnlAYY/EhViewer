# ehviewer-screen-rules

Stateless screen decision rules and shell state machines for `EhViewer`.
Depends on `ehviewer-domain` (for shared contracts, catalog and gallery rules
and `destination`) and `serde`; has no UI, filesystem or network access.

## Modules

- `shell`: the application shell's state, with `back`, `clipboard`, `intent`
  and `snackbar`.
- Lists: `gallery_list`, `list_paging`, `list_pull`, `list_selection`,
  `quick_searches`, `search_bar`, `image_search`, `favorites`, `history` and
  `download`.
- Gallery: `common_operations`, `gallery_detail`, `gallery_detail_body`,
  `gallery_transfers`, `gallery_comments`, `page_actions`, `progress` and
  `reader`.
- Settings and account: `about`, `advanced`, `eh_settings`, `filter`,
  `image_limits`, `privacy`, `security` and `web_view_sign_in`.
- `testing`: the startup values (`PLATFORM`, `CONFIG`) that tests of this
  crate and its callers begin from. Callers enable the `testing` feature for
  their tests only.

## Checks

Run `cargo test -p ehviewer-screen-rules`. All unit tests are offline and
deterministic.
