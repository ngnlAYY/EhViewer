//! V1 transport of `eh_domain::screen::filter`.
use anyhow::ensure;
use eh_domain::screen::filter::{FilterScreenRequest, MAX_REQUEST_BYTES, build_envelope};
use jni::JNIEnv;
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jbyteArray, jint};
use jni_fn::jni_fn;

use super::{decode_request, deref_direct_bytebuffer, jni_throwing};

/// The largest encoded response: the state and the view each hold the
/// filters once, so twice the largest request, and a little more.
const MAX_RESPONSE_BYTES: usize = 2 * MAX_REQUEST_BYTES + 64 * 1024;

/// Applies one filter screen action and returns its CBOR envelope.
#[jni_fn("com.hippo.ehviewer.bridge.screen.FilterScreenBridgeKt")]
pub fn nativeFilterScreenV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    request: JByteBuffer<'_>,
    size: jint,
) -> jbyteArray {
    jni_throwing(&mut env, |env| {
        ensure!(
            usize::try_from(size).is_ok_and(|size| size <= MAX_REQUEST_BYTES),
            "Filter screen request exceeds resource budget"
        );
        let request: FilterScreenRequest =
            decode_request(deref_direct_bytebuffer(env, &request)?, size)?;
        let bytes = serde_cbor::to_vec(&build_envelope(&request))?;
        ensure!(
            bytes.len() <= MAX_RESPONSE_BYTES,
            "Filter screen response exceeds resource budget"
        );
        Ok(env.byte_array_from_slice(&bytes)?.into_raw())
    })
}
