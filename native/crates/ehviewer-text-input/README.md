# ehviewer-text-input

Platform-neutral text input policy. No egui, no Android, no workspace dependencies.

## Modules

- `ime`: full-buffer UTF-16 selection/composition transport, callback leases,
  ordered local action snapshots, bounded fail-closed queue, redacted `Debug`,
  and `OneShotRuntime` (one `run()` per process). Inline regressions.
- `secure_text`: pinned Compose secure-text metadata policy (1500ms reveal,
  UTF-16/codepoint quirks, mode/focus rules). Regressions: `tests/secure_text.rs`.

## Evidence and gates

- Owner coverage ≥95% lines and functions for `src/ime/mod.rs`.
- `bash native/parity/secure-text/check_host.sh --coverage` compiles
  `secure_text` with std-only rustc through a harness named
  `ehviewer_text_input` and enforces its own owner gate.

`secure_text` is not wired into a renderer or IME. Clipboard, undo, autofill and
timer-delivery acceptance remain open.
