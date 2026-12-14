# ehviewer (application)

Composition root of the Rust prototype APK. It owns process entry and wiring only;
no product or business rule lives here.

| Target | Output | Use |
| --- | --- | --- |
| library `ehviewer` (cdylib + rlib) | `libehviewer.so` | Loaded by the `GameActivity` host in `android/` |
| binary `ehviewer` | desktop executable | Host diagnostics with the same UI |

## Modules

- `bootstrap`: `run(options)` starts eframe, enforces the one-shot runtime
  (`ehviewer_text_input::ime::OneShotRuntime`) and composes
  `ehviewer_ui::diagnostics::NativeApp`. On Android it injects
  `ehviewer_android::AndroidIme` through the `ImeProbe` port. `Shell` adapts
  `NativeApp` to `eframe::App`.
- `bootstrap::android`: `android_main`, the `GameActivity` entry (Android only).
  Before the UI starts it installs the JNI runtime and initializes the platform
  TLS trust of `ehviewer_android`.
- `main.rs`: desktop entry with a phone-sized Glow window.

This is the only package that depends on eframe, winit's `GameActivity` backend,
the AccessKit Android adapter and `android_logger`.

## Checks

`python3 -B scripts/build_native.py --abi arm64-v8a` builds this package
(`cargo build --package ehviewer`) and validates exports, ABI headers and the
APK. Nothing is installed or launched. See [README.md](../../README.md).
