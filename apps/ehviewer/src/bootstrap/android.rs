//! `GameActivity` entry. The only owner of `android_main` in this cdylib.

// SAFETY: This separate cdylib is the only owner of android_main. The function
// uses the Rust ABI expected by android-activity, not a fabricated C ABI.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
extern "Rust" fn android_main(activity: winit::platform::android::activity::AndroidApp) {
    init_logging();
    // TLS needs the platform trust store before the first connection.
    match ehviewer_android::runtime::install(&activity) {
        Ok(runtime) => {
            if let Err(error) = ehviewer_android::trust::initialize(runtime) {
                log::error!("Android networking prerequisites failed: {error}");
            }
            // The launch intent and later intents become entries for the screens.
            if let Err(error) = ehviewer_android::entry::install(runtime) {
                log::error!("Android entry points failed: {error}");
            }
        }
        Err(error) => log::error!("Android networking prerequisites failed: {error}"),
    }
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        super::run(eframe::NativeOptions {
            android_app: Some(activity),
            renderer: eframe::Renderer::Glow,
            ..Default::default()
        })
    }));
    // Runtime diagnostics must not serialize application input or credentials.
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(_)) => log::error!("Rust UI runtime failed"),
        Err(_) => log::error!("Rust UI panic contained at application entry"),
    }
}

/// Sends the application's errors to logcat; later calls change nothing.
pub(crate) fn init_logging() {
    crate::services::crash::install_log(Box::new(android_logger::AndroidLogger::new(
        android_logger::Config::default()
            .with_tag("EhViewerRust")
            .with_max_level(log::LevelFilter::Trace),
    )));
}
