//! Process lifecycle: eframe startup and the Android entry.

#[cfg(target_os = "android")]
mod android;

use eframe::egui;
use ehviewer_ui::diagnostics::NativeApp;

/// eframe adapter; presentation stays in `ehviewer-ui`.
struct Shell(NativeApp);

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.render(ui);
    }
}

/// Starts the diagnostic UI using the caller's window/lifecycle integration.
///
/// # Errors
///
/// Returns an eframe error if window creation, graphics initialization, or the
/// event loop fails. Android also rejects any repeated invocation in one process
/// (including after a failed first invocation), because eframe caches its event
/// loop/handler. Restart the prototype process to retry; no Kotlin fallback.
pub fn run(options: eframe::NativeOptions) -> eframe::Result {
    #[cfg(target_os = "android")]
    let (options, bridge) = {
        use winit::platform::android::EventLoopBuilderExtAndroid as _;
        static STARTED: ehviewer_text_input::ime::OneShotRuntime =
            ehviewer_text_input::ime::OneShotRuntime::new();
        if !STARTED.claim() {
            return Err(eframe::Error::AppCreation(Box::new(std::io::Error::other(
                "Android diagnostic runtime already invoked; restart prototype process",
            ))));
        }
        let mut options = options;
        let bridge = options
            .android_app
            .clone()
            .map(ehviewer_android::AndroidIme::new);
        if let Some(handler) = bridge.clone() {
            let previous = options.event_loop_builder.take();
            options.event_loop_builder = Some(Box::new(move |builder| {
                if let Some(previous) = previous {
                    previous(builder);
                }
                builder.with_android_input_handler(move |event| handler.event(event));
            }));
        }
        (options, bridge)
    };
    eframe::run_native(
        "EhViewer Rust — bootstrap",
        options,
        Box::new(move |context| {
            #[cfg(target_os = "android")]
            {
                if let Some(bridge) = bridge {
                    bridge.attach(context.egui_ctx.clone());
                    return Ok(Box::new(Shell(NativeApp::with_ime(Box::new(bridge)))));
                }
            }
            #[cfg(not(target_os = "android"))]
            let _ = context;
            Ok(Box::new(Shell(NativeApp::default())))
        }),
    )
}
