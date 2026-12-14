# Roadmap

The target is a complete Rust application, UI included
([ADR 0002](adr/0002-full-rust-application.md)). Its UI matches the original
EhViewer Android application pixel for pixel; the contract and the source
inventory are in [ui-parity.md](ui-parity.md). The original is the read-only
reference at commit `11c2e80c3` (`parity/tools/original.py`).

## Done

One workspace ([architecture](architecture.md)) holds:

- `ehviewer-domain`: rules and screen logic as typed state, action, view and
  effect types.
- `ehviewer-net`: URL shapes, requests, HTML/JSON parsing, cookies, HTTP
  decisions.
- `ehviewer-archive`, `ehviewer-image`, `ehviewer-codec-limits`: archives,
  image algorithms, allocation limits.
- `ehviewer-database`, `ehviewer-storage`, `ehviewer-preferences`: Room
  schemas and SQLite access, DataStore files.
- `ehviewer-signin`: sign-in reducer and layout. `ehviewer-text-input`: IME
  transport and secure-text policy. `ehviewer-theme`: Material 3 colors.
- `ehviewer-ui`, `ehviewer-android`, `apps/ehviewer`, `android/`: the
  egui/`GameActivity` bootstrap, which shows a diagnostic page and the
  sign-in artwork, and the debug APK packaging.

No screen uses these crates yet.

## Next

| Step | Delivers | Original reference | Completion evidence |
| --- | --- | --- | --- |
| N1 | Application shell: navigation, theme typography, shapes and motion, tonal palette and wallpaper schemes, Material 3 components, insets, back handling | `ui/MainActivity.kt`, `ui/Theme.kt`, `core/ui` | Pixel comparison with the original's Roborazzi baselines; interaction tests |
| N2 | Platform adapters: files and SAF, HTTP transport, cookies and WebView sign-in, notifications, background work | `EhEngine.kt`, `EhCookieStore`, `DownloadService` | Offline tests; device runs with fresh permission |
| N3+ | Screens, one per step, in order: sign-in, lists, gallery detail, reader, downloads, favorites, history, settings | The screen's sources and baselines ([ui-parity.md](ui-parity.md)) | Screenshots and interactions match the original; owners at 95% |
| Cutover | Production identity, signing, upgrade from the original's data | none | The owner's explicit permission |

## Rules

- One finished, bounded feature per commit.
- Every gate runs twice before a commit ([testing](testing.md)).
- Failed attempts and unrun gates are recorded in [progress](progress.md).
- Credentials never cross into Rust logs.
- Tests make no network requests.
- Every device run needs fresh permission.
- No cutover, live-data access, network credentials or APK installation or
  publication without the owner's explicit permission.
