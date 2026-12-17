# ehviewer-screens

Stateful screen models, back-stack navigator, and typed host environment
traits for the application. Every model talks to the host solely through
`env` traits and runs async work through `scope` so all UI logic runs in
deterministic host unit tests.

Depends on `ehviewer-domain`, `ehviewer-screen-rules`, `ehviewer-data`,
`ehviewer-download`, `ehviewer-reader`, `ehviewer-spider`, `ehviewer-thumbnail`,
`ehviewer-i18n`, `ehviewer-preferences`, and `ehviewer-effects`.

## Modules

- `env`: host traits (`Env`, `Lists`, `Favorites`, `Histories`, `Details`,
  `Comments`, `Downloads`, `Searches`, `Libraries`, `Readers`, `Configuration`,
  `Account`, `Transfers`, `WebPages`), `Work<T>` futures, and `Failure`.
- `navigator`, `root`, `router`, `factory`, `scope`, `view`: back-stack entries,
  saved state, destination routing, screen instantiation, revision tracking, and
  async task delivery.
- `gallery_list`, `favorites`, `history`, `downloads`, `gallery_detail`,
  `gallery_comments`, `reader`: list, library, detail, comment, and reader
  screen models with cached per-row download/progress metadata.
- `search_bar`, `image_search`, `gallery_actions`, `account_button`,
  `progress`, `sign_in`, `web_view_sign_in`, `settings`: shared bar/action/sheet
  sub-models, sign-in flows, and settings pages.
- `testing` (`#[cfg(test)]`): scripted host doubles for deterministic model tests.

## Checks

Unit tests (`cargo test -p ehviewer-screens`) drive every screen model and
navigator transition against scripted `testing` host implementations under
paused Tokio time.
