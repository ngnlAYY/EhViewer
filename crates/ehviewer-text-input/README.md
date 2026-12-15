# ehviewer-text-input

Platform-neutral secure-text policy. No UI toolkit, no Android, no workspace
dependencies.

## Modules

- `secure_text`: secure-text metadata policy (1500ms reveal,
  UTF-16/codepoint quirks, mode/focus rules). Regressions: `tests/secure_text.rs`.

## Checks

- `bash parity/secure-text/check_host.sh --coverage` compiles
  `secure_text` with std-only rustc through a harness named
  `ehviewer_text_input` and enforces its own owner gate.

`secure_text` is not wired into a screen yet; the Compose sign-in step decides
whether its rules or the platform text field's own handling serve the password
field.
