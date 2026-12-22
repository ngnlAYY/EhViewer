//! The sign-in page's `WebView` and cookie store on Android.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_locks::Locked;
use ehviewer_signin::web_page::{Area, Cookies, Settings, Surface};

use super::Sink;
use super::calls::{self, WebView};
use super::native::{listeners, register};
use crate::cookies::WebViewJar;
use crate::runtime::Runtime;

/// How long a removed `WebView` lives on: its page may still be sending what it
/// was last asked to, such as the configuration form submitted just before the
/// screen closes.
const DESTROY_DELAY: Duration = Duration::from_secs(30);

/// A `WebView` on the screen and what creates it again.
#[derive(Debug)]
struct Shown {
    view: WebView,
    settings: Settings,
    url: String,
}

/// The `WebView` of the sign-in page.
///
/// Each call is queued on the Java main thread, which runs them in order; a
/// failed call is logged. The page events go to the sink given at creation
/// until the `WebView` is removed; a removed one leaves the screen at once and
/// is destroyed later. A placement after the activity was
/// recreated makes the `WebView` again in the new one, on the page the old one
/// showed.
#[derive(Debug)]
pub struct AndroidSurface {
    runtime: &'static Runtime,
    token: i64,
    shown: Arc<Mutex<Option<Shown>>>,
}

impl AndroidSurface {
    /// A surface whose `WebView` reports its page events to `sink`.
    ///
    /// # Errors
    /// [`crate::runtime::Error`] when the callback classes are not in the
    /// application or their native methods cannot be registered.
    pub fn new(runtime: &'static Runtime, sink: Sink) -> Result<Self, crate::runtime::Error> {
        runtime.with_env(|env, _| register(env, runtime))?;
        Ok(Self {
            runtime,
            token: listeners().add(sink),
            shown: Arc::default(),
        })
    }

    fn queue(
        &self,
        operation: &'static str,
        call: impl FnOnce(
            &Runtime,
            &Mutex<Option<Shown>>,
            &mut jni::Env<'_>,
        ) -> Result<(), crate::runtime::Error>
        + Send
        + 'static,
    ) {
        let runtime = self.runtime;
        let shown = Arc::clone(&self.shown);
        runtime.run_on_main_thread(move || {
            let result = runtime.with_env(|env, _| call(runtime, &shown, env));
            if let Err(error) = result {
                log::error!("WebView {operation}: {error}");
            }
        });
    }
}

impl Drop for AndroidSurface {
    fn drop(&mut self) {
        listeners().remove(self.token);
    }
}

impl Surface for AndroidSurface {
    fn show(&mut self, area: Area, settings: &Settings, url: &str) {
        let (settings, url, token) = (settings.clone(), url.to_owned(), self.token);
        self.queue("show", move |runtime, shown, env| {
            let created = calls::show(env, runtime, token, area, &settings, &url)?;
            *shown.locked() = created.map(|view| Shown {
                view,
                settings,
                url,
            });
            Ok(())
        });
    }

    fn place(&mut self, area: Area) {
        let token = self.token;
        self.queue("place", move |runtime, shown, env| {
            let mut slot = shown.locked();
            let Some(current) = slot.as_ref() else {
                return Ok(());
            };
            if !calls::left_behind(env, runtime, &current.view)? {
                return calls::place(env, &current.view, area);
            }
            let Some(old) = slot.take() else {
                return Ok(());
            };
            let url = calls::url(env, &old.view)?.unwrap_or(old.url);
            calls::detach(env, &old.view)?;
            calls::destroy(env, &old.view)?;
            let created = calls::show(env, runtime, token, area, &old.settings, &url)?;
            *slot = created.map(|view| Shown {
                view,
                settings: old.settings,
                url,
            });
            Ok(())
        });
    }

    fn go_back(&mut self) {
        self.queue("go back", |_, shown, env| {
            shown
                .locked()
                .as_ref()
                .map_or(Ok(()), |shown| calls::go_back(env, &shown.view))
        });
    }

    fn load_url(&mut self, url: &str) {
        let url = url.to_owned();
        self.queue("load url", move |_, shown, env| {
            shown
                .locked()
                .as_ref()
                .map_or(Ok(()), |shown| calls::load_url(env, &shown.view, &url))
        });
    }

    fn remove(&mut self) {
        listeners().remove(self.token);
        let runtime = self.runtime;
        self.queue("remove", move |_, shown, env| {
            let Some(removed) = shown.locked().take() else {
                return Ok(());
            };
            let detached = calls::detach(env, &removed.view);
            runtime.run_on_main_thread_after(DESTROY_DELAY, move || {
                let destroyed = runtime.with_env(|env, _| calls::destroy(env, &removed.view));
                if let Err(error) = destroyed {
                    log::error!("WebView destroy: {error}");
                }
            });
            detached
        });
    }
}

/// The `WebView` cookie store as the sign-in reads it.
#[derive(Debug)]
pub struct JarCookies(pub Arc<WebViewJar>);

impl Cookies for JarCookies {
    fn cloudflare_bypassed(&self) -> bool {
        self.0.is_cloudflare_bypassed()
    }

    fn signed_in(&self) -> bool {
        self.0.has_signed_in()
    }

    fn flush(&self) {
        self.0.flush();
    }
}
