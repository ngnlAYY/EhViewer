//! V1 transport of `eh_domain::screen::web_view_sign_in`.
use anyhow::ensure;
use eh_domain::screen::web_view_sign_in::{
    MAX_REQUEST_BYTES, WebViewSignInScreenRequest, build_envelope,
};
use jni::JNIEnv;
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jbyteArray, jint};
use jni_fn::jni_fn;

use super::{decode_request, deref_direct_bytebuffer, jni_throwing};

/// The largest encoded response: a small state, the view and two effects.
const MAX_RESPONSE_BYTES: usize = 4 * 1024;

/// Applies one `WebView` sign-in screen action and returns its CBOR envelope.
#[jni_fn("com.hippo.ehviewer.bridge.screen.WebViewSignInScreenBridgeKt")]
pub fn nativeWebViewSignInScreenV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    request: JByteBuffer<'_>,
    size: jint,
) -> jbyteArray {
    jni_throwing(&mut env, |env| {
        ensure!(
            usize::try_from(size).is_ok_and(|size| size <= MAX_REQUEST_BYTES),
            "WebView sign-in screen request exceeds resource budget"
        );
        let request: WebViewSignInScreenRequest =
            decode_request(deref_direct_bytebuffer(env, &request)?, size)?;
        let bytes = serde_cbor::to_vec(&build_envelope(&request))?;
        ensure!(
            bytes.len() <= MAX_RESPONSE_BYTES,
            "WebView sign-in screen response exceeds resource budget"
        );
        Ok(env.byte_array_from_slice(&bytes)?.into_raw())
    })
}
