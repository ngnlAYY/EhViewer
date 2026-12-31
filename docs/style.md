# Style

## Formatting and lints

- `cargo fmt --all` with the repository `rustfmt.toml`.
- `[workspace.lints]` denies `missing_docs`, `unsafe_code`,
  `rust_2018_idioms`, `unused_lifetimes` and Clippy `all` and
  `pedantic`. CI runs Clippy with `-D warnings`. A suppression sits on the
  narrowest item and states why; crate-wide allows are not used.
- Rustdoc builds with `-D warnings`.
- `./gradlew spotlessCheck` holds the Kotlin and Gradle sources of
  `client/shared`, `client/android` and `gradle/build-logic` to ktfmt's Google
  style.

## Naming

`cargo xtask names` is the naming gate. Names state
responsibility: it rejects `common`, `helpers`, `manager`, `misc`, `util`
and `utils` as module names, and `cargo xtask layout` also rejects directories
named `shared` inside a Rust package. Inside a module prefer short names (`State`,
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
- Prose is written in English first.

## Translations

- `docs/i18n/<language>/` holds the translations of one language, each under the
  name of its source: `README.md` for the README of the repository, any other for
  the document of `docs/`. Every language has the README, which links to the other
  languages and to the documents translated into its own.
- A translation has the headings and the code blocks of its source; code, commands,
  paths and names stay as they are. It uses the words the application itself uses
  in that language (`rust/crates/ehviewer-i18n/resources`).
- Its first line names the source and the version of it that it translates. A
  change of the source fails `cargo xtask docs` until the translations say the
  same; `cargo xtask docs --update` then records it. The same check finds links
  that lead nowhere in any document.
- The UI contract, the roadmap and the READMEs of the packages are working records
  and stay English.
