# ehviewer (application)

Composition root of the Rust prototype APK. It owns process entry and wiring only;
no product or business rule lives here.

| Target | Output | Use |
| --- | --- | --- |
| library `eh_native` (cdylib + rlib) | `libeh_native.so` | Loaded by the thin Java loader in `native/android/` |
| binary `eh_native` | desktop executable | Host diagnostics with the same UI |

## Modules

- `bootstrap`: `run(options)` starts eframe, enforces the one-shot runtime
  (`ehviewer_text_input::ime::OneShotRuntime`) and composes
  `ehviewer_ui::diagnostics::NativeApp`. On Android it injects
  `ehviewer_android::AndroidIme` through the `ImeProbe` port. `Shell` adapts
  `NativeApp` to `eframe::App`.
- `bootstrap::android`: `android_main`, the `GameActivity` entry (Android only).
- `main.rs`: desktop entry with a phone-sized Glow window.

This is the only package that depends on eframe, winit's `GameActivity` backend,
the AccessKit Android adapter and `android_logger`. The library keeps its
`eh_native` name because the Android loader and APK checks bind that file name.

## Checks

`python3 -B scripts/build_native.py --abi arm64-v8a` builds this package
(`cargo build --package ehviewer`) and validates exports, ABI headers and the
APK. Nothing is installed or launched. See [native/README.md](../../README.md).
