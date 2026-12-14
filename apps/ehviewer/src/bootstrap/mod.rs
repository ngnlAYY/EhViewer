//! Process lifecycle: eframe startup and the Android entry.

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
pub(crate) use android::init_logging;

use std::sync::Arc;

use eframe::egui;
use ehviewer_ui::diagnostics::NativeApp;

use crate::services::{Error, Services, process};

/// eframe adapter; presentation stays in `ehviewer-ui`. It holds the
/// services of the process for the life of the window.
struct Shell {
    app: NativeApp,
    services: Result<Arc<Services>, &'static Error>,
}

impl Shell {
    /// The shell over the services of the process, which `start` builds when
    /// no one did.
    fn new(app: NativeApp, start: impl FnOnce() -> Result<Services, Error>) -> Self {
        let services = process().services(start).map(Arc::clone);
        #[cfg(target_os = "android")]
        if services.is_ok() {
            // Shortcuts that arrived before the download service existed.
            ehviewer_android::entry::apply_shortcuts();
        }
        Self { app, services }
    }

    fn status(&self) -> String {
        match &self.services {
            Ok(_) => "Application services started".to_owned(),
            Err(error) => format!("Application services failed: {error}"),
        }
    }
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let status = self.status();
        egui::Panel::bottom("services").show(ui, |ui| {
            ui.label(status);
        });
        self.app.render(ui);
    }
}

/// Starts the diagnostic UI using the caller's window/lifecycle integration.
///
/// # Errors
///
/// Returns an eframe error if window creation, graphics initialization, or the
/// event loop fails. Android also rejects any repeated invocation in one process
/// (including after a failed first invocation), because eframe caches its event
/// loop/handler. Restart the prototype process to retry.
pub fn run(options: eframe::NativeOptions) -> eframe::Result {
    #[cfg(not(target_os = "android"))]
    crate::services::crash::install_log(Box::new(crate::services::crash::Stderr));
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
                let app = match bridge {
                    Some(bridge) => {
                        bridge.attach(context.egui_ctx.clone());
                        NativeApp::with_ime(Box::new(bridge))
                    }
                    None => NativeApp::default(),
                };
                Ok(Box::new(Shell::new(app, || {
                    let host = crate::services::android::Android::installed()?;
                    Services::start(&host)
                })))
            }
            #[cfg(not(target_os = "android"))]
            {
                let _ = context;
                Ok(Box::new(Shell::new(NativeApp::default(), || {
                    let host = crate::services::Desktop::per_user()?;
                    Services::start(&host)
                })))
            }
        }),
    )
}
