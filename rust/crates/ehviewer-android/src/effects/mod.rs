//! The platform effects on Android through JNI: [`Android`] implements
//! [`Effects`].
//!
//! Intents, the clipboard and the media store run on the calling thread;
//! window changes, pickers, permission requests and the authentication prompt
//! run on the Java main thread. The answers of the last three arrive as
//! [`Event`](ehviewer_effects::event::Event)s through the [`Sink`] given to
//! [`install`], from the Java classes `EffectResult` and
//! `AuthenticationResult`.

mod app_links;
mod authentication;
mod clipboard;
mod downloads;
mod gallery;
mod install;
mod intents;
mod locale;
mod native;
mod network;
mod pickers;
mod provider;
mod window;

use std::fs::File;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use ehviewer_effects::event::{Event, Sink, Ticket, Tickets};
use ehviewer_effects::gallery::NewImage;
use ehviewer_effects::language::AppLanguage;
use ehviewer_effects::port::{Effects, Error as EffectError, Outcome, Visible};
use ehviewer_effects::request::{Permission, Request, Uri};
use ehviewer_effects::sdk::Sdk;
use ehviewer_effects::share::SendIntent;
use jni::objects::{JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};

use crate::runtime::{Error, Runtime};

static INSTALLED: OnceLock<Arc<Android>> = OnceLock::new();

/// The platform effects of the installed runtime.
pub struct Android {
    runtime: &'static Runtime,
    sdk: Sdk,
    sink: Sink,
    tickets: Tickets,
}

impl std::fmt::Debug for Android {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Android").finish_non_exhaustive()
    }
}

/// Registers the native methods of the `EffectResult` and
/// `AuthenticationResult` classes and returns the effects, whose answers go
/// to `sink`; later calls return the installed effects.
///
/// The application calls this at startup, once the runtime has its activity.
///
/// # Errors
/// [`Error`] when a callback class is not in the application, its native
/// methods cannot be registered or the API level cannot be read.
pub fn install(runtime: &'static Runtime, sink: Sink) -> Result<Arc<Android>, Error> {
    if let Some(android) = INSTALLED.get() {
        return Ok(Arc::clone(android));
    }
    runtime.with_env(|env, _| native::register(env, runtime))?;
    let level = runtime.with_env(|env, _| window::sdk_level(env))?;
    native::set_sink(sink.clone());
    let android = Arc::new(Android {
        runtime,
        sdk: Sdk::new(level),
        sink,
        tickets: Tickets::default(),
    });
    Ok(Arc::clone(INSTALLED.get_or_init(|| android)))
}

/// Maps a failed call to the port's error: no activity to handle an intent is
/// `NoHandler`, anything else is logged and `Failed`.
fn failure(what: &str, error: &Error) -> EffectError {
    if error
        .exception()
        .is_some_and(|name| name.ends_with("ActivityNotFoundException"))
    {
        EffectError::NoHandler
    } else {
        log::warn!("{what}: {error}");
        EffectError::Failed
    }
}

impl Android {
    /// Runs `call` with the activity on this thread.
    fn activity<T>(
        &self,
        what: &str,
        call: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Result<T, Error>,
    ) -> Result<T, EffectError> {
        match self
            .runtime
            .with_env(|env, _| self.runtime.with_activity(env, call))
        {
            Ok(Some(value)) => Ok(value),
            Ok(None) => {
                log::warn!("{what}: no activity");
                Err(EffectError::Failed)
            }
            Err(error) => Err(failure(what, &error)),
        }
    }

    /// Runs `call` with the activity on the Java main thread; `failed` runs
    /// when there is no activity or the call fails.
    fn on_main(
        &self,
        what: &'static str,
        call: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Result<(), Error> + Send + 'static,
        failed: impl FnOnce() + Send + 'static,
    ) {
        let runtime = self.runtime;
        runtime.run_on_main_thread(move || {
            match runtime.with_env(|env, _| runtime.with_activity(env, call)) {
                Ok(Some(())) => {}
                Ok(None) => {
                    log::warn!("{what}: no activity");
                    failed();
                }
                Err(error) => {
                    log::warn!("{what}: {error}");
                    failed();
                }
            }
        });
    }

    /// Starts a request that the user answers later.
    fn started(
        &self,
        what: &'static str,
        start: impl FnOnce(&mut Env<'_>, &JObject<'_>, Ticket) -> Result<(), Error> + Send + 'static,
    ) -> Outcome {
        let ticket = self.tickets.next();
        let sink = self.sink.clone();
        self.on_main(
            what,
            move |env, activity| start(env, activity, ticket),
            move || {
                sink.send(Event::Unavailable { ticket });
            },
        );
        Outcome::Started(ticket)
    }

    /// Answers a request at once.
    fn answered(&self, event: impl FnOnce(Ticket) -> Event) -> Outcome {
        let ticket = self.tickets.next();
        self.sink.send(event(ticket));
        Outcome::Started(ticket)
    }
}

impl Effects for Android {
    fn perform(&self, request: Request) -> Result<Outcome, EffectError> {
        match request {
            Request::CopyText { text, sensitive } => {
                clipboard::copy_text(self, &text, sensitive).map(|()| Outcome::Done)
            }
            Request::CopyImage(image) => {
                clipboard::copy_image(self, &image).map(|()| Outcome::Done)
            }
            Request::ShareText(text) => {
                intents::share(self, &SendIntent::text(&text)).map(|()| Outcome::Done)
            }
            Request::ShareImage { image, gallery_url } => {
                intents::share(self, &SendIntent::image(&image, gallery_url.as_deref()))
                    .map(|()| Outcome::Done)
            }
            Request::OpenUrl(url) if url.is_empty() => Ok(Outcome::Done),
            Request::OpenUrl(url) => intents::open_url(self, &url).map(|()| Outcome::Done),
            Request::QueueDownload { url, path } => {
                downloads::queue(self, &url, &path).map(|()| Outcome::Done)
            }
            Request::OpenWith { url, mime } => {
                intents::open_with(self, &url, mime.as_deref()).map(|()| Outcome::Done)
            }
            Request::OpenSettings(screen) => {
                intents::open_settings(self, screen).map(|()| Outcome::Done)
            }
            Request::InstallPackage(file) => install::install(self, &file),
            Request::PickDirectory => Ok(pickers::pick(self, pickers::Contract::Directory)),
            Request::CreateDocument { name, mime } => Ok(pickers::pick(
                self,
                pickers::Contract::CreateDocument { name, mime },
            )),
            Request::OpenDocument { mime } => Ok(pickers::pick(
                self,
                pickers::Contract::OpenDocument { mime },
            )),
            Request::PickImage => Ok(pickers::pick(self, pickers::Contract::Image)),
            Request::RequestPermission(permission) => Ok(pickers::request(self, permission)),
            Request::Authenticate { title } => Ok(authentication::start(self, title)),
            Request::KeepScreenOn(on) => Ok(window::keep_screen_on(self, on)),
            Request::HoldOrientation(orientation) => {
                Ok(window::hold_orientation(self, orientation))
            }
            Request::ReleaseOrientation => Ok(window::release_orientation(self)),
            Request::SetBrightness(brightness) => Ok(window::set_brightness(self, brightness)),
            Request::Bars(effect) => Ok(window::bars(self, effect)),
            Request::SetSecureScreen(secure) => Ok(window::secure(self, secure)),
            Request::MoveTaskToBack => Ok(window::to_back(self)),
            Request::SetAppLanguage(language) => Ok(locale::set(self, &language)),
        }
    }

    fn authentication_supported(&self) -> bool {
        authentication::supported(self)
    }

    fn clipboard_url(&self) -> Option<String> {
        clipboard::url(self)
    }

    fn metered_network(&self) -> bool {
        network::metered(self)
    }

    fn app_links_unverified(&self) -> Option<bool> {
        app_links::unverified(self)
    }

    fn app_language(&self) -> AppLanguage {
        locale::get(self)
    }

    fn bars_visible(&self) -> Option<Visible> {
        window::bars_visible(self)
    }

    fn permission_granted(&self, permission: Permission) -> bool {
        pickers::granted(self, permission)
    }

    fn may_install_packages(&self) -> bool {
        install::allowed(self)
    }

    fn pictures_directory(&self) -> Option<PathBuf> {
        gallery::pictures_directory(self)
    }

    fn insert_image(&self, image: &NewImage) -> Result<Uri, EffectError> {
        gallery::insert(self, image)
    }

    fn open_for_read(&self, source: &Uri) -> io::Result<File> {
        gallery::open_for_read(self, source)
    }

    fn open_for_write(&self, target: &Uri) -> io::Result<File> {
        gallery::open_for_write(self, target)
    }

    fn delete_document(&self, target: &Uri) -> io::Result<()> {
        gallery::delete_document(self, target)
    }

    fn publish_image(&self, image: &Uri) -> Result<(), EffectError> {
        gallery::publish(self, image)
    }

    fn delete_image(&self, image: &Uri) -> Result<(), EffectError> {
        gallery::delete(self, image)
    }
}

/// `Context.getString` of the application string resource `name`.
fn string_resource<'local>(
    env: &mut Env<'local>,
    context: &JObject<'_>,
    name: &str,
) -> Result<JString<'local>, Error> {
    let resources = env
        .call_method(
            context,
            jni_str!("getResources"),
            jni_sig!(() -> android.content.res.Resources),
            &[],
        )?
        .l()?;
    let package = env
        .call_method(
            context,
            jni_str!("getPackageName"),
            jni_sig!(() -> JString),
            &[],
        )?
        .l()?;
    let name = env.new_string(name)?;
    let kind = env.new_string("string")?;
    let id = env
        .call_method(
            &resources,
            jni_str!("getIdentifier"),
            jni_sig!((name: JString, kind: JString, package: JString) -> jint),
            &[
                JValue::Object(&name),
                JValue::Object(&kind),
                JValue::Object(&package),
            ],
        )?
        .i()?;
    let text = env
        .call_method(
            context,
            jni_str!("getString"),
            jni_sig!((id: jint) -> JString),
            &[JValue::Int(id)],
        )?
        .l()?;
    Ok(env.cast_local::<JString<'_>>(text)?)
}
