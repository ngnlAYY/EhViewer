# ehviewer-screens

The stateful screen models, the back-stack navigator and the traits of the
host, independent of any UI toolkit and platform. A model reaches the host
only through `env` traits and runs its async work through `scope`, so the
screens run in deterministic host unit tests. A screen's work ends when the
screen is left, except what it commits (starting and removing downloads,
answering about an earlier download, adopting a reading position), which runs
to its end.

Depends on `ehviewer-domain`, `ehviewer-download`, `ehviewer-effects`,
`ehviewer-i18n`, `ehviewer-image`, `ehviewer-net`, `ehviewer-reader`,
`ehviewer-screen-rules`, `ehviewer-signin` and `ehviewer-thumbnail`.

## Modules

- `env`: the host traits (`Env` and the ports it hands out), `Work<T>`
  futures and `Failure`.
- `base`, `scope`, `view`: what every model holds, its async work and the
  wake of the pump, and the revisions a renderer follows.
- `navigator`, `root`, `router`, `factory`: the back stack with its saved
  form, the application root, the platform's answers and the model of each
  destination. A model that sets something on the window gives it back when a
  push covers its entry and sets it again when the entry is on top again or a
  new activity attaches to it; the reader holds the orientation, the screen,
  the brightness and the system bars only while it is on top.
- `gallery_list`, `favorites`, `history`, `downloads`, `gallery_detail`,
  `gallery_comments`, `reader`: the list, library, detail, comment and reader
  screens. A comment post that succeeds leaves a draft changed after it was
  sent.
  The reader model composes the view the pages are decoded for (the viewport
  the viewer tells, the reading mode, the scale type and the landscape zoom
  setting) and gives it to the loader before the first decode and at each
  change.
- `gallery_update`: the update dialog of the downloads and the detail screen.
  It reads the newer gallery, judges which pages can be kept and, confirmed,
  starts the download through `gallery_actions`, which stores the answer about
  the earlier download once the download has started. The downloads screen
  also judges its marked cards while it is open and checks the downloads when
  the last complete automatic check is a day old; the detail screen offers the
  update on a card.
- `search_bar`, `gallery_actions`, `account_button`: the parts several screens
  share.
- `version_check`: the check for newer versions of the downloads, history and
  favorites screens. A screen runs one at a time, shows how far it came and can
  cancel it; leaving the screen stops it. Those screens mark the galleries
  known to have a newer version (local favorites only, never cloud ones; the
  downloads only while the newer version is not downloaded).

  A newer version takes over from an earlier one. `gallery_detail` records the
  link when a newer version is picked and, each time it shows its page, has the
  gallery adopt the earlier reading position. `gallery_actions` starts the
  download of one new gallery in the label of the earlier version's download and,
  once it has started, asks whether to delete that download after the newer one
  has finished; several galleries at once, and downloads already listed, are not
  affected.
- `image_search`, `progress`, `sign_in`, `web_view_sign_in`, `settings`: the
  remaining screens and the application lock. The lock asks at each resume
  whether the device can authenticate and is open where it cannot; a query
  without an answer leaves it as it is.
- `testing` (test builds): scripted doubles of the host.

## Checks

The unit tests drive the models and the navigator against the `testing` doubles
under paused Tokio time. The coverage gate is `cargo xtask coverage`.
