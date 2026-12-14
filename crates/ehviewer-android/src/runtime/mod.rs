//! The JVM and the application `Context`.

use std::sync::OnceLock;
use std::{fmt, io};

use jni::errors::Error as JniError;
use jni::objects::{JClass, JClassLoader, JObject};
use jni::refs::{Global, LoaderContext};
use jni::strings::JNIStr;
use jni::{Env, JavaVM, jni_sig, jni_str};
use winit::platform::android::activity::AndroidApp;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

/// A failure of a JNI call, with the Java exception it raised cleared.
#[derive(Debug)]
pub struct Error(JniError);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "JNI call failed: {}", self.0)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

impl Error {
    /// The kind of I/O failure this is: a security exception is a denied
    /// permission, a missing file or document is not found.
    #[must_use]
    pub fn kind(&self) -> io::ErrorKind {
        match &self.0 {
            JniError::CaughtJavaException { name, .. } if name.ends_with("SecurityException") => {
                io::ErrorKind::PermissionDenied
            }
            JniError::CaughtJavaException { name, .. }
                if name.ends_with("FileNotFoundException") =>
            {
                io::ErrorKind::NotFound
            }
            _ => io::ErrorKind::Other,
        }
    }
}

impl Error {
    /// The class name of the Java exception behind this error, if any.
    #[must_use]
    pub fn exception(&self) -> Option<&str> {
        match &self.0 {
            JniError::CaughtJavaException { name, .. } => Some(name),
            _ => None,
        }
    }
}

impl From<JniError> for Error {
    fn from(error: JniError) -> Self {
        Self(error)
    }
}

/// The process's JVM, the application `Context` and its class loader.
///
/// Installed once at startup by [`install`]; every thread reaches the JVM
/// through [`Runtime::with_env`].
pub struct Runtime {
    app: OnceLock<AndroidApp>,
    context: Global<JObject<'static>>,
    loader: Global<JClassLoader<'static>>,
}

impl fmt::Debug for Runtime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Runtime").finish_non_exhaustive()
    }
}

/// Installs the runtime of `app` on the first call and returns it; later
/// calls return the installed runtime. A runtime installed from a context
/// gains the main-thread queue of `app`.
///
/// The context is the application's, which outlives the activity.
///
/// # Errors
/// [`Error`] when the application context or its class loader cannot be
/// read.
pub fn install(app: &AndroidApp) -> Result<&'static Runtime, Error> {
    let runtime = if let Some(runtime) = RUNTIME.get() {
        runtime
    } else {
        let built = build(app)?;
        RUNTIME.get_or_init(|| built)
    };
    // The first activity wins; a later call changes nothing.
    let _ = runtime.app.set(app.clone());
    Ok(runtime)
}

/// Installs the runtime of `context` on the first call and returns it; later
/// calls return the installed runtime. A process the scheduler starts for a
/// background job has no activity: its runtime has no main-thread queue until
/// [`install`] adds one.
///
/// # Errors
/// [`Error`] when the application context or its class loader cannot be
/// read.
pub fn install_context(
    env: &mut Env<'_>,
    context: &JObject<'_>,
) -> Result<&'static Runtime, Error> {
    if let Some(runtime) = RUNTIME.get() {
        return Ok(runtime);
    }
    let (context, loader) = application_of(env, context)?;
    let built = Runtime {
        app: OnceLock::new(),
        context: env.new_global_ref(&context)?,
        loader: env.new_global_ref(&loader)?,
    };
    Ok(RUNTIME.get_or_init(|| built))
}

/// The installed runtime, or `None` before [`install`].
#[must_use]
pub fn installed() -> Option<&'static Runtime> {
    RUNTIME.get()
}

fn build(app: &AndroidApp) -> Result<Runtime, Error> {
    let vm = JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> Result<Runtime, Error> {
        let activity: jni::sys::jobject = app.activity_as_ptr().cast();
        let (context, loader) = application_context(env, activity)?;
        Ok(Runtime {
            app: OnceLock::new(),
            context: env.new_global_ref(&context)?,
            loader: env.new_global_ref(&loader)?,
        })
    })
}

#[allow(
    unsafe_code,
    reason = "wraps the activity reference android-activity owns"
)]
fn application_context<'local>(
    env: &mut Env<'local>,
    activity: jni::sys::jobject,
) -> Result<(JObject<'local>, JClassLoader<'local>), Error> {
    // SAFETY: android-activity keeps this global reference to the Activity
    // valid while its AndroidApp lives, and the caller holds one. The Cast
    // does not own the reference, so it is never deleted, and it does not
    // outlive this call.
    let activity = unsafe { env.as_cast_raw::<JObject<'_>>(&activity)? };
    application_of(env, &activity)
}

/// The application context of `context` and its class loader.
fn application_of<'local>(
    env: &mut Env<'local>,
    context: &JObject<'_>,
) -> Result<(JObject<'local>, JClassLoader<'local>), Error> {
    let context = env
        .call_method(
            context,
            jni_str!("getApplicationContext"),
            jni_sig!(() -> android.content.Context),
            &[],
        )?
        .l()?;
    let loader = env
        .call_method(
            &context,
            jni_str!("getClassLoader"),
            jni_sig!(() -> JClassLoader),
            &[],
        )?
        .l()?;
    let loader = env.cast_local::<JClassLoader<'_>>(loader)?;
    Ok((context, loader))
}

impl Runtime {
    /// Runs `call` on the current thread, attached to the JVM, with the
    /// application context. Local references end with the call; a Java
    /// exception becomes the error.
    ///
    /// # Errors
    /// The error `call` returns.
    pub fn with_env<T, E>(
        &self,
        call: impl FnOnce(&mut Env<'_>, &Global<JObject<'static>>) -> Result<T, E>,
    ) -> Result<T, E>
    where
        E: From<JniError>,
    {
        JavaVM::singleton()?.attach_current_thread(|env| call(env, &self.context))
    }

    /// The intent the main activity holds: the one that started it, or the
    /// latest one it received. Null without an activity or when the activity
    /// has none.
    ///
    /// # Errors
    /// [`Error`] when the call fails.
    #[allow(
        unsafe_code,
        reason = "wraps the activity reference android-activity owns"
    )]
    pub fn activity_intent<'local>(&self, env: &mut Env<'local>) -> Result<JObject<'local>, Error> {
        let Some(app) = self.app.get() else {
            return Ok(JObject::null());
        };
        let activity: jni::sys::jobject = app.activity_as_ptr().cast();
        // SAFETY: android-activity keeps this global reference to the Activity
        // valid while its AndroidApp lives, and `self` holds one. The Cast
        // does not own the reference, so it is never deleted, and it does not
        // outlive this call.
        let activity = unsafe { env.as_cast_raw::<JObject<'_>>(&activity)? };
        Ok(env
            .call_method(
                &*activity,
                jni_str!("getIntent"),
                jni_sig!(() -> android.content.Intent),
                &[],
            )?
            .l()?)
    }

    /// Runs `call` with the main activity, which must be called on the Java
    /// main thread for calls that touch views. Returns `None` without an
    /// activity.
    ///
    /// # Errors
    /// The error `call` returns, or [`Error`] when the activity reference
    /// cannot be wrapped.
    #[allow(
        unsafe_code,
        reason = "wraps the activity reference android-activity owns"
    )]
    pub fn with_activity<T>(
        &self,
        env: &mut Env<'_>,
        call: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Result<T, Error>,
    ) -> Result<Option<T>, Error> {
        let Some(app) = self.app.get() else {
            return Ok(None);
        };
        let activity: jni::sys::jobject = app.activity_as_ptr().cast();
        // SAFETY: android-activity keeps this global reference to the Activity
        // valid while its AndroidApp lives, and `self` holds one. The Cast
        // does not own the reference, so it is never deleted, and it does not
        // outlive this call.
        let activity = unsafe { env.as_cast_raw::<JObject<'_>>(&activity)? };
        call(env, &activity).map(Some)
    }

    /// The class loader of the application's classes.
    #[must_use]
    pub const fn class_loader(&self) -> &Global<JClassLoader<'static>> {
        &self.loader
    }

    /// Loads the application class `name`: threads that Java did not create
    /// find only framework classes by name.
    ///
    /// # Errors
    /// [`Error`] when the class is not in the application.
    pub fn load_class<'local>(
        &self,
        env: &mut Env<'local>,
        name: &JNIStr,
    ) -> Result<JClass<'local>, Error> {
        Ok(LoaderContext::Loader(&self.loader).load_class(env, name, true)?)
    }

    /// Queues `job` on the Java main thread, which has a `Looper`. Without an
    /// activity there is no queue: the job is dropped and the drop is logged.
    pub fn run_on_main_thread(&self, job: impl FnOnce() + Send + 'static) {
        match self.app.get() {
            Some(app) => app.run_on_java_main_thread(Box::new(job)),
            None => log::error!("no main thread queue before the activity starts"),
        }
    }
}
