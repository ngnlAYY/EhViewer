//! The `android.webkit.WebView` calls, on the Java main thread.

use ehviewer_signin::web_page::{Area, Settings};
use jni::objects::{JObject, JString};
use jni::refs::Global;
use jni::sys::jlong;
use jni::{Env, JValue, jni_sig, jni_str};

use crate::runtime::{Error, Runtime};

/// A `WebView` the activity holds.
pub(super) type WebView = Global<JObject<'static>>;

/// `View.VISIBLE` and `View.GONE`.
const VISIBLE: i32 = 0;
const GONE: i32 = 8;

/// Creates the `WebView`, configures it, loads `url` and adds it to the
/// activity's content in `area`. `None` without an activity.
pub(super) fn show(
    env: &mut Env<'_>,
    runtime: &Runtime,
    token: jlong,
    area: Area,
    settings: &Settings,
    url: &str,
) -> Result<Option<WebView>, Error> {
    runtime.with_activity(env, |env, activity| {
        let view = env.new_object(
            jni_str!("android/webkit/WebView"),
            jni_sig!((context: android.content.Context) -> void),
            &[JValue::Object(activity)],
        )?;
        configure(env, &view, settings)?;
        attach_clients(env, runtime, &view, token)?;
        let url = env.new_string(url)?;
        env.call_method(
            &view,
            jni_str!("loadUrl"),
            jni_sig!((url: JString) -> void),
            &[JValue::Object(&url)],
        )?;
        set_visibility(env, &view, area)?;
        let layout = layout(env, area)?;
        env.call_method(
            activity,
            jni_str!("addContentView"),
            jni_sig!((view: android.view.View, params: android.view.ViewGroup::LayoutParams) -> void),
            &[JValue::Object(&view), JValue::Object(&layout)],
        )?;
        Ok(env.new_global_ref(&view)?)
    })
}

/// Moves `view` to `area`. An empty area hides it, which also takes the
/// focus and the key input from it; the page stays loaded.
pub(super) fn place(env: &mut Env<'_>, view: &WebView, area: Area) -> Result<(), Error> {
    set_visibility(env, view, area)?;
    let layout = layout(env, area)?;
    env.call_method(
        view,
        jni_str!("setLayoutParams"),
        jni_sig!((params: android.view.ViewGroup::LayoutParams) -> void),
        &[JValue::Object(&layout)],
    )?;
    Ok(())
}

/// Whether the runtime has an activity and `view` was made for another one.
pub(super) fn left_behind(
    env: &mut Env<'_>,
    runtime: &Runtime,
    view: &WebView,
) -> Result<bool, Error> {
    let context = env
        .call_method(
            view,
            jni_str!("getContext"),
            jni_sig!(() -> android.content.Context),
            &[],
        )?
        .l()?;
    let same = runtime.with_activity(env, |env, activity| {
        Ok(env.is_same_object(activity, &context)?)
    })?;
    Ok(same == Some(false))
}

/// `WebView.getUrl`; `None` before the first page.
pub(super) fn url(env: &mut Env<'_>, view: &WebView) -> Result<Option<String>, Error> {
    let url = env
        .call_method(view, jni_str!("getUrl"), jni_sig!(() -> JString), &[])?
        .l()?;
    if url.is_null() {
        return Ok(None);
    }
    let url = env.cast_local::<JString<'_>>(url)?;
    Ok(Some(url.try_to_string(env)?))
}

fn set_visibility(env: &mut Env<'_>, view: &JObject<'_>, area: Area) -> Result<(), Error> {
    let visibility = if area.is_empty() { GONE } else { VISIBLE };
    env.call_method(
        view,
        jni_str!("setVisibility"),
        jni_sig!((visibility: jint) -> void),
        &[JValue::Int(visibility)],
    )?;
    Ok(())
}

/// `WebView.goBack`.
pub(super) fn go_back(env: &mut Env<'_>, view: &WebView) -> Result<(), Error> {
    env.call_method(view, jni_str!("goBack"), jni_sig!(() -> void), &[])?;
    Ok(())
}

/// `WebView.loadUrl`.
pub(super) fn load_url(env: &mut Env<'_>, view: &WebView, url: &str) -> Result<(), Error> {
    let url = env.new_string(url)?;
    env.call_method(
        view,
        jni_str!("loadUrl"),
        jni_sig!((url: JString) -> void),
        &[JValue::Object(&url)],
    )?;
    Ok(())
}

/// Removes `view` from its parent, which keeps its page running.
pub(super) fn detach(env: &mut Env<'_>, view: &WebView) -> Result<(), Error> {
    let parent = env
        .call_method(
            view,
            jni_str!("getParent"),
            jni_sig!(() -> android.view.ViewParent),
            &[],
        )?
        .l()?;
    if !parent.is_null() {
        env.call_method(
            &parent,
            jni_str!("removeView"),
            jni_sig!((view: android.view.View) -> void),
            &[JValue::Object(view)],
        )?;
    }
    Ok(())
}

/// `WebView.destroy`, for a detached `view`: its page ends with whatever it
/// had not sent yet.
pub(super) fn destroy(env: &mut Env<'_>, view: &WebView) -> Result<(), Error> {
    env.call_method(view, jni_str!("destroy"), jni_sig!(() -> void), &[])?;
    Ok(())
}

fn configure(env: &mut Env<'_>, view: &JObject<'_>, settings: &Settings) -> Result<(), Error> {
    let web_settings = env
        .call_method(
            view,
            jni_str!("getSettings"),
            jni_sig!(() -> android.webkit.WebSettings),
            &[],
        )?
        .l()?;
    for (name, value) in [
        (
            jni_str!("setBuiltInZoomControls"),
            settings.built_in_zoom_controls,
        ),
        (
            jni_str!("setDisplayZoomControls"),
            settings.display_zoom_controls,
        ),
        (
            jni_str!("setJavaScriptEnabled"),
            settings.javascript_enabled,
        ),
    ] {
        env.call_method(
            &web_settings,
            name,
            jni_sig!((enabled: boolean) -> void),
            &[JValue::Bool(value)],
        )?;
    }
    let agent = env.new_string(&settings.user_agent)?;
    env.call_method(
        &web_settings,
        jni_str!("setUserAgentString"),
        jni_sig!((agent: JString) -> void),
        &[JValue::Object(&agent)],
    )?;
    Ok(())
}

fn attach_clients(
    env: &mut Env<'_>,
    runtime: &Runtime,
    view: &JObject<'_>,
    token: jlong,
) -> Result<(), Error> {
    let client = runtime.load_class(env, jni_str!("moe.tarsin.ehviewer.rust.WebPageClient"))?;
    let client = env.new_object(
        &client,
        jni_sig!((token: jlong) -> void),
        &[JValue::Long(token)],
    )?;
    env.call_method(
        view,
        jni_str!("setWebViewClient"),
        jni_sig!((client: android.webkit.WebViewClient) -> void),
        &[JValue::Object(&client)],
    )?;
    // Without a chrome client the WebView cancels the page's `alert` and
    // `confirm` dialogs.
    let chrome = env.new_object(
        jni_str!("android/webkit/WebChromeClient"),
        jni_sig!(() -> void),
        &[],
    )?;
    env.call_method(
        view,
        jni_str!("setWebChromeClient"),
        jni_sig!((client: android.webkit.WebChromeClient) -> void),
        &[JValue::Object(&chrome)],
    )?;
    Ok(())
}

/// `FrameLayout.LayoutParams(width, height)` with the margins that put the
/// top-left corner at the area's.
fn layout<'local>(env: &mut Env<'local>, area: Area) -> Result<JObject<'local>, Error> {
    let layout = env.new_object(
        jni_str!("android/widget/FrameLayout$LayoutParams"),
        jni_sig!((width: jint, height: jint) -> void),
        &[JValue::Int(area.width), JValue::Int(area.height)],
    )?;
    env.call_method(
        &layout,
        jni_str!("setMargins"),
        jni_sig!((left: jint, top: jint, right: jint, bottom: jint) -> void),
        &[
            JValue::Int(area.left),
            JValue::Int(area.top),
            JValue::Int(0),
            JValue::Int(0),
        ],
    )?;
    Ok(layout)
}
