# ehviewer-signin

Pure SignIn domain: no egui, no platform, no I/O, no workspace dependencies.

## Modules

- `state`: original SignIn interaction reducer. Owns no credentials, HTTP,
  cookies or session authority. Regressions: `tests/state.rs`.
- `layout`: source-anchored logical-dp placement, measured-widget boundary and
  the shared expanded scroll. Regressions: `tests/layout.rs`.

## Evidence and gates

- Source-bound baseline: `parity/fixtures/signin/`
  (`parity/tools/export_signin_baseline.py --check`, reads the original commit).
- Owner coverage ≥95% lines and functions for `src/state/mod.rs` and
  `src/layout/mod.rs`.
- `src/layout/mod.rs` is a recorded layout-baseline exception (821 production
  lines). Split it by section when the product SignIn renderer lands; never grow it.

Since C5 slice 1 the Android app runs `state` through `ehviewer_domain::screen::sign_in`
(app workspace, by path), and Compose renders its view. `LoginState::parts`,
`from_parts` and `restored` let that host keep the state between actions and
rebuild a recreated screen. `layout` is not connected to a product renderer.
