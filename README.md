# EhViewer (Rust)

The `EhViewer` application written in Rust, UI included
([ADR 0008](docs/adr/0008-full-rust-application.md),
[ADR 0012](docs/adr/0012-rust-application-repository.md)).

**Not a feature-complete EhViewer replacement yet.** The shipped application
is still the original Kotlin one. It was removed from this branch on
2026-12-14; commit `11c2e80c3` is the last one that carries it, and the parity
lanes read its sources, resources and screenshot baselines from there
(`parity/tools/original.py`). Product UI must match the
[original presentation and interaction contracts](docs/ui-parity.md); stock
egui controls are not accepted as equivalent Material 3 widgets.

## Layout

| Path | Contents |
| --- | --- |
| `apps/ehviewer` | Composition root: library `eh_native` (`libeh_native.so`) and a desktop binary |
| `crates/eh_*` | The core: rules and screen decisions (`eh_domain`), the site (`eh_net`), archives, images, codec limits |
| `crates/ehviewer-*` | Storage, preferences, SignIn, text input, UI and the Android adapter |
| `android/` | AGP packaging project: the `GameActivity` loader, manifest, Gradle wrapper |
| `vendor/` | Patched upstream crates: winit, zip, lzma-rust2, image-webp |
| `test_data/` | Offline fixtures several crates share |
| `parity/` | Evidence lanes bound to the original application |
| `scripts/` | Gates and tools: layout, naming, coverage, APK build |
| `docs/` | [Architecture](docs/architecture.md), [roadmap](docs/roadmap.md), [progress](docs/progress.md), [decisions](docs/adr/), [testing](docs/testing.md) |

Layers, dependency direction and the enforced layout rules are in
[docs/architecture.md](docs/architecture.md). Each package has its own README.

## Requirements

- Rust: the nightly, components and Android targets pinned in
  `rust-toolchain.toml`.
- Python 3.12 or newer for the gates and lanes; a JDK (`.java-version`) for
  the packaging project and the JVM oracles.
- Android SDK 37, Build Tools 37.0.0 and NDK 29.0.14206865 for Android builds.
  The SDK resolves from `--sdk`, the Android environment, or `local.properties`.

## Checks

The CI workflow (`.github/workflows/ci.yml`) runs these; every commit runs them
first, the unit tests twice.

```sh
cargo fmt --all -- --check
python3 -B scripts/check_source_layout.py
python3 -B scripts/check_rewrite_names.py
python3 -B -m unittest discover -s scripts/tests -t .
python3 -B -m unittest discover -s parity/tests
python3 -B vendor/winit/tests/android_input_handler.py -v
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
RUSTDOCFLAGS='-D warnings' cargo doc --locked --workspace --all-features --no-deps
python3 -B parity/jvm-utf8/verify.py          # also writes the oracle a test replays
cargo test --locked --workspace --all-features
# Parity lanes
python3 -B scripts/export_signin_artwork.py --check
python3 -B parity/tools/export_signin_baseline.py --output parity/fixtures/signin --check
bash parity/secure-text/check_host.sh --coverage
python3 -I parity/datastore-serializer/verify.py
python3 -I parity/ktor-cookies/verify.py
bash parity/database-schema/verify.sh
python3 -B parity/icu-like/verify.py
python3 -I parity/room-paging/verify.py
python3 -I parity/room-delegate/export.py --check
python3 -I parity/room-migrations/export.py --check
python3 -B parity/material3-colors/export.py --check   # --fetch downloads its pinned jars once
# Owner coverage: each owner has its own 95% line and function gate
for gate in p1 p2 p3 p4 p5 followup cookie http preview_token screen updater; do
  python3 -B "scripts/check_${gate}_coverage.py"
done
```

The application owners measured from one workspace report are checked with
`scripts/check_native_coverage.py` (see the CI step). Android Clippy runs for
the three ABIs with the NDK compilers.

## Running

Desktop execution needs working X11/Wayland and OpenGL/EGL; use
`cargo run --locked --bin eh_native` only with a suitable display. Headless
tests consume upload batches without claiming actual rendering.

## Android debug APK

```sh
python3 -B scripts/build_native.py --abi arm64-v8a --abi x86_64 --abi armeabi-v7a --jobs 2
# Single-ABI iteration:
python3 -B scripts/build_native.py --abi arm64-v8a
```

`android/` packages the framework DEX and resources and the thin loader; Gradle
invokes Cargo through `scripts/build_native.py --compile-only`. Prefab
GameActivity glue is disabled because android-activity owns its patched glue.
JNI staging contains exactly the requested ABIs.

The builder validates target features, GameActivity exports, ELF ABI headers,
real DEX class definitions, Maven framework artifact hashes and class
inventory, compile SDK stubs and narrowly named D8 support classes; unknown JVM
origins are rejected. APK identity, SDK levels, merged permissions, 16-KiB ZIP
alignment and signatures are checked before it writes
`build/android/ehviewer-rust-bootstrap.apk`. Signing uses the local Gradle
debug key; the APK verifies v1/v2.

Nothing is installed or launched. The ID `moe.tarsin.ehviewer.rust.prototype`
cannot upgrade the original application; its data stays untouched.

## Acceptance still blocked

Min SDK 23 / target 37 are build contracts, not device evidence. The bootstrap
requires OpenGL ES 3. CJK fonts and IME, selection and autofill, TalkBack,
lifecycle, system bars, predictive Back, touch arbitration, rotation and
restore, low memory and the original UI screenshots remain unrun on a device.

Android winit's password-purpose and cursor-area calls are no-ops. The raw
TextEvent/TextAction route reaches only a diagnostic page and bypasses neither
secure-text/autofill policy nor Android font, bidi and inset gates; native
text/action slots coalesce, lack focus IDs and are not transactional. Do not
route credentials or session effects through it, and do not use a stock egui
password field as the original secure field. See
[input gates](docs/ui-parity.md#android-input-gates).

## License

GPL-3.0-or-later; see [LICENSE](LICENSE) and [NOTICE](NOTICE).
