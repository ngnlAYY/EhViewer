//! The window of the main activity: flags, orientation, brightness, the
//! system bars and the move of its task to the background.

use std::sync::Mutex;

use ehviewer_domain::screen::shell::system_bars::{BarsBehavior, BarsEffect};
use ehviewer_effects::port::{Outcome, Visible};
use ehviewer_effects::window::{Brightness, Orientation};
use jni::errors::Error as JniError;
use jni::objects::JObject;
use jni::{Env, JValue, jni_sig, jni_str};

use super::Android;
use crate::runtime::{Error, Runtime};

/// `WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON`.
const KEEP_SCREEN_ON: i32 = 0x80;

/// `WindowManager.LayoutParams.FLAG_SECURE`.
const SECURE: i32 = 0x2000;

/// The orientation the first hold replaced.
static HELD: Mutex<Option<i32>> = Mutex::new(None);

/// `Build.VERSION.SDK_INT`.
pub(super) fn sdk_level(env: &mut Env<'_>) -> Result<u32, JniError> {
    let level = env
        .get_static_field(
            jni_str!("android/os/Build$VERSION"),
            jni_str!("SDK_INT"),
            jni_sig!(jint),
        )?
        .i()?;
    Ok(u32::try_from(level).unwrap_or_default())
}

/// Keeps the screen on with the window flag, or clears the flag.
pub(super) fn keep_screen_on(android: &Android, on: bool) -> Outcome {
    flag(android, "keep screen on", KEEP_SCREEN_ON, on)
}

/// Marks the window secure with its flag, or clears the flag.
pub(super) fn secure(android: &Android, secure: bool) -> Outcome {
    flag(android, "secure screen", SECURE, secure)
}

/// Sends the activity's task to the background with `moveTaskToBack`.
pub(super) fn to_back(android: &Android) -> Outcome {
    android.on_main(
        "move task to back",
        |env, activity| {
            env.call_method(
                activity,
                jni_str!("moveTaskToBack"),
                jni_sig!((non_root: jboolean) -> jboolean),
                &[JValue::Bool(true)],
            )?;
            Ok(())
        },
        || {},
    );
    Outcome::Done
}

fn flag(android: &Android, what: &'static str, flag: i32, set: bool) -> Outcome {
    android.on_main(
        what,
        move |env, activity| {
            let window = window(env, activity)?;
            if set {
                env.call_method(
                    &window,
                    jni_str!("addFlags"),
                    jni_sig!((flags: jint) -> void),
                    &[JValue::Int(flag)],
                )?;
            } else {
                env.call_method(
                    &window,
                    jni_str!("clearFlags"),
                    jni_sig!((flags: jint) -> void),
                    &[JValue::Int(flag)],
                )?;
            }
            Ok(())
        },
        || {},
    );
    Outcome::Done
}

/// Sets `screenBrightness` of the window's attributes.
pub(super) fn set_brightness(android: &Android, brightness: Brightness) -> Outcome {
    android.on_main(
        "set brightness",
        move |env, activity| {
            let window = window(env, activity)?;
            let attributes = env
                .call_method(
                    &window,
                    jni_str!("getAttributes"),
                    jni_sig!("()Landroid/view/WindowManager$LayoutParams;"),
                    &[],
                )?
                .l()?;
            env.set_field(
                &attributes,
                jni_str!("screenBrightness"),
                jni_sig!(jfloat),
                JValue::Float(brightness.window_value()),
            )?;
            env.call_method(
                &window,
                jni_str!("setAttributes"),
                jni_sig!("(Landroid/view/WindowManager$LayoutParams;)V"),
                &[JValue::Object(&attributes)],
            )?;
            Ok(())
        },
        || {},
    );
    Outcome::Done
}

/// Forces `orientation` when it differs from the current one; the first hold
/// remembers the orientation to restore.
pub(super) fn hold_orientation(android: &Android, orientation: Orientation) -> Outcome {
    android.on_main(
        "hold orientation",
        move |env, activity| {
            let current = requested_orientation(env, activity)?;
            HELD.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get_or_insert(current);
            request_orientation(env, activity, current, orientation.flag())
        },
        || {},
    );
    Outcome::Done
}

/// Restores the orientation the first hold replaced.
pub(super) fn release_orientation(android: &Android) -> Outcome {
    android.on_main(
        "release orientation",
        |env, activity| {
            let held = HELD
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take();
            if let Some(original) = held {
                let current = requested_orientation(env, activity)?;
                request_orientation(env, activity, current, original)?;
            }
            Ok(())
        },
        || {},
    );
    Outcome::Done
}

fn requested_orientation(env: &mut Env<'_>, activity: &JObject<'_>) -> Result<i32, Error> {
    Ok(env
        .call_method(
            activity,
            jni_str!("getRequestedOrientation"),
            jni_sig!(() -> jint),
            &[],
        )?
        .i()?)
}

fn request_orientation(
    env: &mut Env<'_>,
    activity: &JObject<'_>,
    current: i32,
    wanted: i32,
) -> Result<(), Error> {
    if current != wanted {
        env.call_method(
            activity,
            jni_str!("setRequestedOrientation"),
            jni_sig!((orientation: jint) -> void),
            &[JValue::Int(wanted)],
        )?;
    }
    Ok(())
}

/// Changes the system bars through the window's insets controller.
pub(super) fn bars(android: &Android, effect: BarsEffect) -> Outcome {
    let runtime = android.runtime;
    android.on_main(
        "system bars",
        move |env, activity| apply_bars(env, runtime, activity, effect),
        || {},
    );
    Outcome::Done
}

fn apply_bars(
    env: &mut Env<'_>,
    runtime: &Runtime,
    activity: &JObject<'_>,
    effect: BarsEffect,
) -> Result<(), Error> {
    let controller = controller(env, runtime, activity)?;
    match effect {
        BarsEffect::SetBehavior(behavior) => {
            let field = match behavior {
                BarsBehavior::Default => jni_str!("BEHAVIOR_DEFAULT"),
                BarsBehavior::TransientBySwipe => {
                    jni_str!("BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE")
                }
            };
            let class = runtime.load_class(
                env,
                jni_str!("androidx.core.view.WindowInsetsControllerCompat"),
            )?;
            let value = env.get_static_field(&class, field, jni_sig!(jint))?.i()?;
            env.call_method(
                &controller,
                jni_str!("setSystemBarsBehavior"),
                jni_sig!((behavior: jint) -> void),
                &[JValue::Int(value)],
            )?;
        }
        BarsEffect::ShowStatusBar => show_or_hide(env, runtime, &controller, Bar::Status, true)?,
        BarsEffect::HideStatusBar => show_or_hide(env, runtime, &controller, Bar::Status, false)?,
        BarsEffect::ShowNavigationBar => {
            show_or_hide(env, runtime, &controller, Bar::Navigation, true)?;
        }
        BarsEffect::HideNavigationBar => {
            show_or_hide(env, runtime, &controller, Bar::Navigation, false)?;
        }
        BarsEffect::SetDarkStatusBarContent(dark) => {
            env.call_method(
                &controller,
                jni_str!("setAppearanceLightStatusBars"),
                jni_sig!((light: jboolean) -> void),
                &[JValue::Bool(dark)],
            )?;
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Bar {
    Status,
    Navigation,
}

/// `WindowInsetsCompat.Type.statusBars()` or `navigationBars()`.
fn bar_type(env: &mut Env<'_>, runtime: &Runtime, bar: Bar) -> Result<i32, Error> {
    let class = runtime.load_class(env, jni_str!("androidx.core.view.WindowInsetsCompat$Type"))?;
    let name = match bar {
        Bar::Status => jni_str!("statusBars"),
        Bar::Navigation => jni_str!("navigationBars"),
    };
    Ok(env
        .call_static_method(&class, name, jni_sig!(() -> jint), &[])?
        .i()?)
}

fn show_or_hide(
    env: &mut Env<'_>,
    runtime: &Runtime,
    controller: &JObject<'_>,
    bar: Bar,
    show: bool,
) -> Result<(), Error> {
    let kind = bar_type(env, runtime, bar)?;
    let name = if show {
        jni_str!("show")
    } else {
        jni_str!("hide")
    };
    env.call_method(
        controller,
        name,
        jni_sig!((types: jint) -> void),
        &[JValue::Int(kind)],
    )?;
    Ok(())
}

/// `WindowCompat.getInsetsController` of the activity's window.
fn controller<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    activity: &JObject<'_>,
) -> Result<JObject<'local>, Error> {
    let window = window(env, activity)?;
    let decor = decor(env, &window)?;
    let class = runtime.load_class(env, jni_str!("androidx.core.view.WindowCompat"))?;
    Ok(env
        .call_static_method(
            &class,
            jni_str!("getInsetsController"),
            jni_sig!("(Landroid/view/Window;Landroid/view/View;)Landroidx/core/view/WindowInsetsControllerCompat;"),
            &[JValue::Object(&window), JValue::Object(&decor)],
        )?
        .l()?)
}

/// Which bars the root window insets show; `None` without a window or
/// insets.
pub(super) fn bars_visible(android: &Android) -> Option<Visible> {
    let runtime = android.runtime;
    runtime
        .with_env(|env, _| {
            runtime.with_activity(env, |env, activity| {
                let window = window(env, activity)?;
                let decor = decor(env, &window)?;
                let class = runtime.load_class(env, jni_str!("androidx.core.view.ViewCompat"))?;
                let insets = env
                    .call_static_method(
                        &class,
                        jni_str!("getRootWindowInsets"),
                        jni_sig!("(Landroid/view/View;)Landroidx/core/view/WindowInsetsCompat;"),
                        &[JValue::Object(&decor)],
                    )?
                    .l()?;
                if insets.is_null() {
                    return Ok(None);
                }
                let mut visible = |bar| -> Result<bool, Error> {
                    let kind = bar_type(env, runtime, bar)?;
                    Ok(env
                        .call_method(
                            &insets,
                            jni_str!("isVisible"),
                            jni_sig!((types: jint) -> boolean),
                            &[JValue::Int(kind)],
                        )?
                        .z()?)
                };
                Ok(Some(Visible {
                    status: visible(Bar::Status)?,
                    navigation: visible(Bar::Navigation)?,
                }))
            })
        })
        .unwrap_or_else(|error| {
            log::warn!("system bars: {error}");
            None
        })
        .flatten()
}

fn window<'local>(env: &mut Env<'local>, activity: &JObject<'_>) -> Result<JObject<'local>, Error> {
    Ok(env
        .call_method(
            activity,
            jni_str!("getWindow"),
            jni_sig!(() -> android.view.Window),
            &[],
        )?
        .l()?)
}

fn decor<'local>(env: &mut Env<'local>, window: &JObject<'_>) -> Result<JObject<'local>, Error> {
    Ok(env
        .call_method(
            window,
            jni_str!("getDecorView"),
            jni_sig!(() -> android.view.View),
            &[],
        )?
        .l()?)
}
