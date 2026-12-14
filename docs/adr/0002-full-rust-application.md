# ADR 0002: The application is written in Rust, UI included

- Status: Accepted

## Context

EhViewer is an Android gallery client. The project owner chose a pure Rust
application: UI, navigation, state, networking, persistence, settings,
downloads, background work, codecs and archives.

## Decision

- Project-owned application code is Rust. Android services, framework classes,
  the SDK and NDK, and third-party libraries are platform dependencies; the
  only JVM code in the repository is the loader and framework packaging under
  `android/`. No application logic lives there.
- Rules have one owner crate. In-process callers use typed Rust APIs: state
  structs, action enums, view and effect types.
- The UI is the egui/`GameActivity` bootstrap for now. The final toolkit is
  decided later, after a device gate for CJK fonts and IME, clipboard and
  selection, TalkBack, safe areas, touch, rotation, suspension and memory
  pressure. Compiling or showing a window is not that evidence.
- The UI matches the original EhViewer Android application pixel for pixel;
  stock egui controls are not accepted as Material 3 equivalents. The contract
  is [ui-parity.md](../ui-parity.md).
- The bootstrap has its own application ID, no access to the original
  application's data, no network or storage permissions and a disposable
  debug key.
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
- Progress is tracked in the [roadmap](../roadmap.md); unrun gates and failed
  attempts are recorded in [progress](../progress.md).
