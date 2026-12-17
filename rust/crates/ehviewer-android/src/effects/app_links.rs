//! The verification state of the application's links.

use jni::objects::JObject;
use jni::{Env, JValue, jni_sig, jni_str};

use super::Android;
use crate::runtime::Error;

/// `DomainVerificationUserState.DOMAIN_STATE_NONE`.
const DOMAIN_STATE_NONE: i32 = 0;

/// Whether a host of the application's links has no verification and no user
/// choice, from `DomainVerificationManager.getDomainVerificationUserState`;
/// `None` before Android 12 or when the state cannot be read.
pub(super) fn unverified(android: &Android) -> Option<bool> {
    if !android.sdk.verifies_app_links() {
        return None;
    }
    android.activity("read app links", read).ok().flatten()
}

fn read(env: &mut Env<'_>, activity: &JObject<'_>) -> Result<Option<bool>, Error> {
    let package = env
        .call_method(
            activity,
            jni_str!("getPackageName"),
            jni_sig!(() -> JString),
            &[],
        )?
        .l()?;
    let service = env.new_string("domain_verification")?;
    let manager = env
        .call_method(
            activity,
            jni_str!("getSystemService"),
            jni_sig!((name: JString) -> java.lang.Object),
            &[JValue::Object(&service)],
        )?
        .l()?;
    if manager.is_null() {
        return Ok(None);
    }
    let state = env
        .call_method(
            &manager,
            jni_str!("getDomainVerificationUserState"),
            jni_sig!(
                (package: JString)
                    -> android.content.pm.verify.domain.DomainVerificationUserState
            ),
            &[JValue::Object(&package)],
        )?
        .l()?;
    if state.is_null() {
        return Ok(None);
    }
    let hosts = env
        .call_method(
            &state,
            jni_str!("getHostToStateMap"),
            jni_sig!(() -> java.util.Map),
            &[],
        )?
        .l()?;
    let values = env
        .call_method(
            &hosts,
            jni_str!("values"),
            jni_sig!(() -> java.util.Collection),
            &[],
        )?
        .l()?;
    let iterator = env
        .call_method(
            &values,
            jni_str!("iterator"),
            jni_sig!(() -> java.util.Iterator),
            &[],
        )?
        .l()?;
    loop {
        let more = env
            .call_method(&iterator, jni_str!("hasNext"), jni_sig!(() -> boolean), &[])?
            .z()?;
        if !more {
            return Ok(Some(false));
        }
        let value = env
            .call_method(
                &iterator,
                jni_str!("next"),
                jni_sig!(() -> java.lang.Object),
                &[],
            )?
            .l()?;
        let number = env
            .call_method(&value, jni_str!("intValue"), jni_sig!(() -> jint), &[])?
            .i()?;
        if number == DOMAIN_STATE_NONE {
            return Ok(Some(true));
        }
    }
}
