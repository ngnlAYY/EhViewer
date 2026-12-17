# ehviewer-signin

Sign-in interaction, layout and the `WebView` sign-in page. No UI toolkit, no
platform and no I/O; it depends on `ehviewer-domain` (the `WebView` sign-in reducer) and
`ehviewer-net` (the `User-Agent`).

## Modules

- `state`: SignIn interaction reducer. Owns no credentials, HTTP,
  cookies or session authority. Regressions: `tests/state.rs`.
- `layout`: screen-anchored logical-dp placement, measured-widget boundary and
  the shared expanded scroll. Regressions: `tests/layout.rs`.
- `web_page`: the site's sign-in page in a platform `WebView`. `Area` is the
  rectangle in pixels the UI gives (below the app bar, inside the insets),
  `Settings` the `WebView` configuration (scripts, pinch zoom without buttons,
  the mobile `User-Agent`), `Event` and `Page` the page callbacks as typed
  events and the loading state they make, and `Screen` the screen over a
  `Surface` (the platform `WebView`: show, place, back, load a URL, remove) and `Cookies`
  (the cookie store's facts and flush). `Screen` runs the reducer of
  `ehviewer_domain::screen::web_view_sign_in`: each change of the page between
  loading and finished is reported with the cookie facts read at that moment,
  the cookies are flushed before a sign-in completes, and it returns the
  `Request`s the host runs (begin the attempt, turn "Desktop site" off,
  complete the attempt, leave). Back goes through the page's history first.
  Regressions: `tests/web_page.rs`.

## Checks

- Owner coverage ≥95% lines and functions for `src/state/mod.rs`,
  `src/layout/mod.rs`, `src/web_page/page.rs` and `src/web_page/screen.rs`.
- `src/layout/mod.rs` is a recorded layout-baseline exception (821 production
  lines). Split it by section when the Compose sign-in screen lands; never grow it.

`LoginState::parts`, `from_parts` and `restored` let a host keep the state
between actions and rebuild a recreated screen. `layout` is not connected to the
Compose UI.
