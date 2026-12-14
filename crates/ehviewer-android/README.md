# ehviewer-android

Android platform adapters. Every module is `cfg(target_os = "android")`; on the
host this crate is empty.

## Modules

- `ime`: `AndroidIme`, the SDK editor bridge on winit's `GameActivity` raw
  text hook, driven by `ehviewer_text_input::ime::Session`. Implements
  `ehviewer_ui::diagnostics::ImeProbe` for the diagnostic page only.

## Dependencies (Android only)

`egui`, `winit` (vendored, `android-game-activity`), `ehviewer-text-input`,
`ehviewer-ui`.

## Gates

Android Clippy for aarch64, x86_64 and armv7 with all targets. Its one test is
compiled for Android but not run on the host. Callback/SDK effect execution and
device behavior are not covered by host coverage.
