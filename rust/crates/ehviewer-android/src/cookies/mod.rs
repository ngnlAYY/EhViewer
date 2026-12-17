//! The `WebView` `CookieManager` behind the cookie jar.

mod completion;

use ehviewer_http::CookieManager;
use jni::objects::{JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};

use crate::detached;
use crate::runtime::{Error, Runtime};

/// The `ehviewer_http` cookie jar of the application: the `WebView` cookie
/// manager under the rules of the cookie store.
pub type WebViewJar = ehviewer_http::ManagedJar<WebViewCookies>;

/// `android.webkit.CookieManager`, reached through JNI from any thread.
///
/// A failed call is logged without its cookie text; a read then finds no
/// cookies and a write stores none. A removal and its flush run to the end
/// even when the caller stops waiting.
#[derive(Clone, Copy, Debug)]
pub struct WebViewCookies {
    runtime: &'static Runtime,
}

impl WebViewCookies {
    /// The manager of the installed runtime.
    #[must_use]
    pub const fn new(runtime: &'static Runtime) -> Self {
        Self { runtime }
    }

    /// The cookie jar over this manager.
    #[must_use]
    pub const fn jar(self) -> WebViewJar {
        ehviewer_http::ManagedJar::new(self)
    }

    fn call<T>(
        self,
        operation: &str,
        call: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Result<T, Error>,
    ) -> Option<T> {
        let result = self.runtime.with_env(|env, _| {
            let manager = env
                .call_static_method(
                    jni_str!("android/webkit/CookieManager"),
                    jni_str!("getInstance"),
                    jni_sig!(() -> android.webkit.CookieManager),
                    &[],
                )?
                .l()?;
            call(env, &manager)
        });
        result
            .inspect_err(|error| log::error!("WebView cookie {operation}: {error}"))
            .ok()
    }
}

impl CookieManager for WebViewCookies {
    fn cookie(&self, url: &str) -> Option<String> {
        self.call("read", |env, manager| {
            let url = env.new_string(url)?;
            let cookie = env
                .call_method(
                    manager,
                    jni_str!("getCookie"),
                    jni_sig!((url: JString) -> JString),
                    &[JValue::Object(&url)],
                )?
                .l()?;
            if cookie.is_null() {
                return Ok(None);
            }
            let cookie = env.cast_local::<JString<'_>>(cookie)?;
            Ok(Some(cookie.try_to_string(env)?))
        })
        .flatten()
    }

    fn set_cookie(&self, url: &str, header: &str) {
        self.call("write", |env, manager| {
            let url = env.new_string(url)?;
            let header = env.new_string(header)?;
            env.call_method(
                manager,
                jni_str!("setCookie"),
                jni_sig!((url: JString, value: JString) -> void),
                &[JValue::Object(&url), JValue::Object(&header)],
            )?;
            Ok(())
        });
    }

    fn flush(&self) {
        self.call("flush", |env, manager| {
            env.call_method(manager, jni_str!("flush"), jni_sig!(() -> void), &[])?;
            Ok(())
        });
    }

    async fn remove_all_cookies(&self) {
        let cookies = *self;
        detached::run_to_completion(async move {
            completion::remove_all(cookies.runtime).await;
            cookies.flush();
        })
        .await;
    }
}
