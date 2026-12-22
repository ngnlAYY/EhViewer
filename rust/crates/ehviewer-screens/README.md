# ehviewer-screens

The stateful screen models, the back-stack navigator and the traits of the
host, independent of any UI toolkit and platform. A model reaches the host
only through `env` traits and runs its async work through `scope`, so the
screens run in deterministic host unit tests. A screen's work ends when the
screen is left, except what it commits (starting and removing downloads), which
runs to its end.

Depends on `ehviewer-domain`, `ehviewer-download`, `ehviewer-effects`,
`ehviewer-i18n`, `ehviewer-net`, `ehviewer-reader`, `ehviewer-screen-rules`,
`ehviewer-signin` and `ehviewer-thumbnail`.

## Modules

- `env`: the host traits (`Env` and the ports it hands out), `Work<T>`
  futures and `Failure`.
- `base`, `scope`, `view`: what every model holds, its async work and the
  wake of the pump, and the revisions a renderer follows.
- `navigator`, `root`, `router`, `factory`: the back stack with its saved
  form, the application root, the platform's answers and the model of each
  destination.
- `gallery_list`, `favorites`, `history`, `downloads`, `gallery_detail`,
  `gallery_comments`, `reader`: the list, library, detail, comment and reader
  screens.
- `search_bar`, `gallery_actions`, `account_button`: the parts several screens
  share.
- `image_search`, `progress`, `sign_in`, `web_view_sign_in`, `settings`: the
  remaining screens and the application lock.
- `testing` (test builds): scripted doubles of the host.

## Checks

The unit tests drive the models and the navigator against the `testing` doubles
under paused Tokio time. The coverage gate is `cargo xtask coverage`.
