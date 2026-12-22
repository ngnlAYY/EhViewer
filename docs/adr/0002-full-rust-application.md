# ADR 0002: The application's behaviour is Rust

- Status: Accepted

## Context

EhViewer is an Android gallery client. The project owner chose Rust for the
whole application behind the UI: navigation, screen state, networking,
persistence, settings, downloads, background work, codecs and archives. The
UI is Compose Multiplatform over this core
([ADR 0013](0013-compose-multiplatform-ui.md)).

## Decision

- Project-owned behaviour is Rust. The Kotlin and Java code under `client/shared/`
  and `client/android/` is the UI and thin platform glue; Android services,
  framework classes, the SDK and NDK, and third-party libraries are platform
  dependencies.
- Rules have one owner crate. In-process callers use typed Rust APIs: state
  structs, action enums, view and effect types.
- The UI follows the original EhViewer Android application closely in its look,
  interactions and usage, and looks good; it need not be pixel-identical. The
  contract is [ui-parity.md](../ui-parity.md).
- A screen is accepted on a device gate for CJK fonts and IME, clipboard and
  selection, TalkBack, safe areas, touch, rotation, suspension and memory
  pressure. Compiling or showing a window is not that evidence.
- The debug build has its own application ID, no access to the original
  application's data and a disposable debug key.
- No unimplemented function reports success. Data upgrades need copied
  fixtures, transactional migration and recovery tests; live data is never used
  for experiments.
- Replacing the shipped application requires the owner's explicit permission.
  Network credentials, live-data access and installing or publishing an APK
  need it too.

## Consequences

- New crates exist only for an implemented responsibility.
- Every screen is accepted against the original's screenshots and interaction
  traces, not against a redesign.
- Open work and unrun device checks are listed in the
  [roadmap](../roadmap.md).
