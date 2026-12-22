//! The JVM and the application `Context`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use std::{fmt, io};

use jni::errors::Error as JniError;
use jni::objects::{JClass, JClassLoader, JObject};
use jni::refs::{Global, LoaderContext};
use jni::strings::JNIStr;
use jni::sys::jlong;
use jni::{Env, JValue, JavaVM, NativeMethod, jni_sig, jni_str, native_method};

use ehviewer_locks::Locked;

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
    /// What failed, without message text: the Java exception's class, or the
    /// JNI failure, which names classes, methods and fields but no values.
    #[must_use]
    pub fn cause(&self) -> String {
        match &self.0 {
            JniError::CaughtJavaException { name, .. } => name.clone(),
            other => other.to_string(),
        }
    }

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
/// Installed once at startup by [`install_context`]; every thread reaches the
/// JVM through [`Runtime::with_env`].
pub struct Runtime {
    activity: Mutex<Option<Arc<Global<JObject<'static>>>>>,
    context: Global<JObject<'static>>,
    loader: Global<JClassLoader<'static>>,
}

impl fmt::Debug for Runtime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Runtime").finish_non_exhaustive()
    }
}

/// Installs the runtime of `activity` on the first call and makes `activity`
/// the main activity: later calls return the installed runtime and replace
/// the activity.
///
/// The runtime's context is the application's, which outlives the activity.
///
/// # Errors
/// [`Error`] when the application context or its class loader cannot be
/// read, or the activity cannot be referenced.
pub fn install(env: &mut Env<'_>, activity: &JObject<'_>) -> Result<&'static Runtime, Error> {
    let runtime = install_context(env, activity)?;
    let reference = Arc::new(env.new_global_ref(activity)?);
    *runtime.activity.locked() = Some(reference);
    Ok(runtime)
}

/// Releases `activity` when it is the main activity, so that a destroyed
/// activity is not kept; the runtime has no main activity until [`install`]
/// is called again.
///
/// # Errors
/// [`Error`] when the two references cannot be compared.
pub fn release(env: &mut Env<'_>, activity: &JObject<'_>) -> Result<(), Error> {
    let Some(runtime) = RUNTIME.get() else {
        return Ok(());
    };
    let mut current = runtime.activity.locked();
    if let Some(held) = current.as_ref()
        && env.is_same_object(held.as_ref(), activity)?
    {
        *current = None;
    }
    Ok(())
}

/// Installs the runtime of `context` on the first call and returns it; later
/// calls return the installed runtime. A process the scheduler starts for a
/// background job has no activity: its runtime has none until [`install`]
/// adds one.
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
        activity: Mutex::new(None),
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

    /// The main activity, if there is one.
    fn activity(&self) -> Option<Arc<Global<JObject<'static>>>> {
        self.activity.locked().clone()
    }

    /// The intent the main activity holds: the one that started it, or the
    /// latest one it received. Null without an activity or when the activity
    /// has none.
    ///
    /// # Errors
    /// [`Error`] when the call fails.
    pub fn activity_intent<'local>(&self, env: &mut Env<'local>) -> Result<JObject<'local>, Error> {
        let Some(activity) = self.activity() else {
            return Ok(JObject::null());
        };
        Ok(env
            .call_method(
                activity.as_ref(),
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
    /// The error `call` returns.
    pub fn with_activity<T>(
        &self,
        env: &mut Env<'_>,
        call: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Result<T, Error>,
    ) -> Result<Option<T>, Error> {
        let Some(activity) = self.activity() else {
            return Ok(None);
        };
        call(env, activity.as_ref()).map(Some)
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

    /// Queues `job` on the Java main thread, which has a `Looper`. A job
    /// that cannot be queued is dropped and the drop is logged.
    pub fn run_on_main_thread(&self, job: impl FnOnce() + Send + 'static) {
        self.run_on_main_thread_after(Duration::ZERO, job);
    }

    /// [`Runtime::run_on_main_thread`], with `job` queued to run once `delay`
    /// has passed.
    pub fn run_on_main_thread_after(&self, delay: Duration, job: impl FnOnce() + Send + 'static) {
        let token = jobs::store(Box::new(job));
        if let Err(error) = self.with_env(|env, _| self.post(env, token, delay)) {
            log::error!("main thread queue: {error}");
            drop(jobs::take(token));
        }
    }

    /// Posts the Java `MainThreadJob` of `token` to the main `Looper`, to run
    /// after `delay`.
    fn post(&self, env: &mut Env<'_>, token: jlong, delay: Duration) -> Result<(), Error> {
        let class = self.load_class(env, jni_str!("moe.tarsin.ehviewer.rust.MainThreadJob"))?;
        jobs::register(env, &class)?;
        let job = env.new_object(
            &class,
            jni_sig!((token: jlong) -> void),
            &[JValue::Long(token)],
        )?;
        let handler = main_handler(env)?;
        let posted = env
            .call_method(
                handler.as_ref(),
                jni_str!("postDelayed"),
                jni_sig!((job: java.lang.Runnable, millis: jlong) -> boolean),
                &[
                    JValue::Object(&job),
                    JValue::Long(jlong::try_from(delay.as_millis()).unwrap_or(jlong::MAX)),
                ],
            )?
            .z()?;
        if posted {
            Ok(())
        } else {
            Err(Error(JniError::JavaException))
        }
    }
}

/// The `Handler` of the main `Looper`, made once per process.
fn main_handler(env: &mut Env<'_>) -> Result<&'static Global<JObject<'static>>, Error> {
    static HANDLER: OnceLock<Global<JObject<'static>>> = OnceLock::new();
    if let Some(handler) = HANDLER.get() {
        return Ok(handler);
    }
    let looper = env
        .call_static_method(
            jni_str!("android/os/Looper"),
            jni_str!("getMainLooper"),
            jni_sig!(() -> android.os.Looper),
            &[],
        )?
        .l()?;
    let handler_class = env.find_class(jni_str!("android/os/Handler"))?;
    let handler = env.new_object(
        &handler_class,
        jni_sig!((looper: android.os.Looper) -> void),
        &[JValue::Object(&looper)],
    )?;
    let handler = env.new_global_ref(&handler)?;
    Ok(HANDLER.get_or_init(|| handler))
}

/// The jobs queued for the main thread, by the token their Java `Runnable`
/// carries.
mod jobs {
    use super::{
        BTreeMap, Env, Error, JClass, Locked, Mutex, NativeMethod, OnceLock, jlong, native_method,
    };

    type Job = Box<dyn FnOnce() + Send>;

    #[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
    const RUN: NativeMethod<'static> = native_method! {
        java_type = "moe.tarsin.ehviewer.rust.MainThreadJob",
        static fn run(token: jlong),
    };

    struct Queue {
        next: jlong,
        pending: BTreeMap<jlong, Job>,
    }

    static QUEUE: Mutex<Queue> = Mutex::new(Queue {
        next: 1,
        pending: BTreeMap::new(),
    });
    static REGISTERED: OnceLock<()> = OnceLock::new();

    /// Keeps `job` and returns its token.
    pub(super) fn store(job: Job) -> jlong {
        let mut queue = QUEUE.locked();
        let token = queue.next;
        queue.next += 1;
        queue.pending.insert(token, job);
        token
    }

    /// Takes the job of `token` out of the queue.
    pub(super) fn take(token: jlong) -> Option<Job> {
        QUEUE.locked().pending.remove(&token)
    }

    /// Registers the native method of `MainThreadJob` once.
    pub(super) fn register(env: &mut Env<'_>, class: &JClass<'_>) -> Result<(), Error> {
        if REGISTERED.get().is_some() {
            return Ok(());
        }
        crate::framework::register_natives(env, class, &[RUN])?;
        let _ = REGISTERED.set(());
        Ok(())
    }

    #[allow(clippy::unnecessary_wraps, reason = "native_method! requires a Result")]
    fn run<'local>(
        _env: &mut Env<'local>,
        _class: JClass<'local>,
        token: jlong,
    ) -> Result<(), Error> {
        if let Some(job) = take(token) {
            job();
        }
        Ok(())
    }
}
