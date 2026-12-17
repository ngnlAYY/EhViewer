# Style

## Formatting and lints

- `cargo fmt --all` with the repository `rustfmt.toml`.
- `[workspace.lints]` denies `missing_docs`, `unsafe_code`,
  `rust_2018_idioms`, `unused_lifetimes` and Clippy `all` and
  `pedantic`. CI runs Clippy with `-D warnings`. A suppression sits on the
  narrowest item and states why; crate-wide allows are not used.
- Rustdoc builds with `-D warnings`.

## Naming

`python3 -B tools/scripts/check_names.py` is the naming gate. Names state
responsibility; `common`, `helpers`, `misc`, `shared`, `util` and
`utils` are rejected. Inside a module prefer short names (`State`,
`Action`, `View`, `Effect`, `Error`) over repeating the module name.

## Source layout

The rules of [architecture.md](architecture.md#source-layout-rules) apply:
modules are directories, no `#[path]`, files stay under the line limits.

## Comments and documentation

- Comments and docs describe what the code does and why, in present tense.
- They describe the current application only: no history, no old code paths,
  no compatibility or fallback notes, no references to phases or slices, no
  to-do lists. Redundant code and text are deleted, not annotated.
- Module docs explain behaviour. Public items have docs stating their contract.
- A README is short: what the crate does, its modules, its dependencies, how
  it is checked.
- Prose is English.
