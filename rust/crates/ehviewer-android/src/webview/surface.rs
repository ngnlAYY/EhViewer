//! The sign-in page's `WebView` and cookie store on Android.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ehviewer_signin::web_page::{Area, Cookies, Settings, Surface};

use super::Sink;
use super::calls::{self, WebView};
use super::native::{listeners, register};
use crate::cookies::WebViewJar;
use crate::runtime::Runtime;

/// The `WebView` of the sign-in page.
///
/// Each call is queued on the Java main thread, which runs them in order; a
/// failed call is logged. The page events go to the sink given at creation
/// until the `WebView` is removed.
#[derive(Debug)]
pub struct AndroidSurface {
    runtime: &'static Runtime,
    token: i64,
    view: Arc<Mutex<Option<WebView>>>,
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
            view: Arc::default(),
        })
    }

    fn queue(
        &self,
        operation: &'static str,
        call: impl FnOnce(
            &Runtime,
            &Mutex<Option<WebView>>,
            &mut jni::Env<'_>,
        ) -> Result<(), crate::runtime::Error>
        + Send
        + 'static,
    ) {
        let runtime = self.runtime;
        let view = Arc::clone(&self.view);
        runtime.run_on_main_thread(move || {
            let result = runtime.with_env(|env, _| call(runtime, &view, env));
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

fn locked(view: &Mutex<Option<WebView>>) -> MutexGuard<'_, Option<WebView>> {
    view.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Surface for AndroidSurface {
    fn show(&mut self, area: Area, settings: &Settings, url: &str) {
        let (settings, url, token) = (settings.clone(), url.to_owned(), self.token);
        self.queue("show", move |runtime, view, env| {
            let created = calls::show(env, runtime, token, area, &settings, &url)?;
            *locked(view) = created;
            Ok(())
        });
    }

    fn place(&mut self, area: Area) {
        self.queue("place", move |_, view, env| {
            locked(view)
                .as_ref()
                .map_or(Ok(()), |view| calls::place(env, view, area))
        });
    }

    fn go_back(&mut self) {
        self.queue("go back", |_, view, env| {
            locked(view)
                .as_ref()
                .map_or(Ok(()), |view| calls::go_back(env, view))
        });
    }

    fn load_url(&mut self, url: &str) {
        let url = url.to_owned();
        self.queue("load url", move |_, view, env| {
            locked(view)
                .as_ref()
                .map_or(Ok(()), |view| calls::load_url(env, view, &url))
        });
    }

    fn remove(&mut self) {
        listeners().remove(self.token);
        self.queue("remove", |_, view, env| {
            let removed = locked(view).take();
            removed
                .as_ref()
                .map_or(Ok(()), |view| calls::remove(env, view))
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
