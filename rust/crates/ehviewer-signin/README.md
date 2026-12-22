# ehviewer-signin

Sign-in interaction and the `WebView` sign-in page. No UI toolkit, no platform
and no I/O; it depends on `ehviewer-screen-rules` (the `WebView` sign-in reducer),
`ehviewer-net` (the `User-Agent`) and `serde`.

## Modules

- `state`: SignIn interaction reducer. Owns no credentials, HTTP,
  cookies or session authority. Regressions: `tests/state.rs`.
- `web_page`: the site's sign-in page in a platform `WebView`. `Area` is the
  rectangle in pixels the UI gives (below the app bar, inside the insets),
  `Settings` the `WebView` configuration (scripts, pinch zoom without buttons,
  the mobile `User-Agent`), `Event` and `Page` the page callbacks as typed
  events (a `WebView` gone with its renderer included, which leaves no
  history to go back through) and the state they make, and `Screen` the screen over a
  `Surface` (the platform `WebView`: show, place, back, load a URL, remove) and `Cookies`
  (the cookie store's facts and flush). `Screen` runs the reducer of
  `ehviewer_screen_rules::web_view_sign_in`: each change of the page between
  loading and finished is reported with the cookie facts read at that moment,
  the cookies are flushed before a sign-in completes, and it returns the
  `Request`s the host runs (begin the attempt, turn "Desktop site" off,
  complete the attempt, leave). Back goes through the page's history first.
  Regressions: `tests/web_page.rs`.

## Checks

`cargo xtask coverage --run` requires 95% line and function coverage of every
source.

`LoginState::parts`, `from_parts` and `restored` let a host keep the state
between actions and rebuild a recreated screen.
