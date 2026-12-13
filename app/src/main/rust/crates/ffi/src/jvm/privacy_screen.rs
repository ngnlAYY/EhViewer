//! V1 transport of `eh_domain::screen::privacy`.
use anyhow::ensure;
use eh_domain::screen::privacy::{MAX_REQUEST_BYTES, PrivacyScreenRequest, build_envelope};
use jni::JNIEnv;
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jbyteArray, jint};
use jni_fn::jni_fn;

use super::{decode_request, deref_direct_bytebuffer, jni_throwing};

/// The largest encoded response: a few effects, far below this.
const MAX_RESPONSE_BYTES: usize = 64 * 1024;

/// Applies one privacy screen action and returns its CBOR envelope.
#[jni_fn("com.hippo.ehviewer.bridge.screen.PrivacyScreenBridgeKt")]
pub fn nativePrivacyScreenV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    request: JByteBuffer<'_>,
    size: jint,
) -> jbyteArray {
    jni_throwing(&mut env, |env| {
        ensure!(
            usize::try_from(size).is_ok_and(|size| size <= MAX_REQUEST_BYTES),
            "Privacy screen request exceeds resource budget"
        );
        let request: PrivacyScreenRequest =
            decode_request(deref_direct_bytebuffer(env, &request)?, size)?;
        let bytes = serde_cbor::to_vec(&build_envelope(&request))?;
        ensure!(
            bytes.len() <= MAX_RESPONSE_BYTES,
            "Privacy screen response exceeds resource budget"
        );
        Ok(env.byte_array_from_slice(&bytes)?.into_raw())
    })
}
