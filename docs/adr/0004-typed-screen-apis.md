# ADR 0004: Screen logic is typed Rust

- Status: Accepted

## Context

The rules of each screen (sign-in, gallery list, reader, downloads and so on)
and the HTTP decisions of the site are consumed by the Rust application in
process. They need no serialization boundary.

## Decision

`ehviewer-domain` and `ehviewer-net` expose plain typed Rust APIs:

- State is a public struct the caller owns (`Clone`, `Debug`, `PartialEq`,
  `Eq` where possible), built by a constructor.
- Actions are an enum whose variants carry exactly the data each needs.
- A step is `fn update(&mut self, action: Action) -> Vec<Effect>` with
  `fn view(&self) -> View`, or a function returning a result struct.
  Effects describe what the platform must do; the logic performs none.
- Real input checks stay: values from the network, files, users and platform
  reports (clock, sizes) are validated where they enter.
- Inside a module names are short (`State`, `Action`, `View`, `Effect`,
  `Error`).
- There are no serialization formats, envelopes, versions or size limits
  between crates. Serde is used only for real JSON, HTML and file formats.
- Credentials, tokens and candidate URLs never appear in errors or logs.

## Consequences

- Tests call the API directly with the same inputs and expected results the
  screens require; there are no encoded test tables.
- Platform adapters implement ports defined beside the logic and execute its
  effects.
