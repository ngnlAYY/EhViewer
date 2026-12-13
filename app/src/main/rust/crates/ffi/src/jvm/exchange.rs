//! V1 transport of `eh_net::exchange`.
use anyhow::ensure;
use eh_net::exchange::{ExchangeRequest, MAX_REQUEST_BYTES, build_envelope};
use jni::JNIEnv;
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jbyteArray, jint};
use jni_fn::jni_fn;

use super::{decode_request, deref_direct_bytebuffer, jni_throwing};

/// The largest encoded response.
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

/// Plans one `EhEngine` exchange and returns its CBOR envelope.
#[jni_fn("com.hippo.ehviewer.bridge.http.ExchangeBridgeKt")]
pub fn nativeExchangeV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    request: JByteBuffer<'_>,
    size: jint,
) -> jbyteArray {
    jni_throwing(&mut env, |env| {
        ensure!(
            usize::try_from(size).is_ok_and(|size| size <= MAX_REQUEST_BYTES),
            "Exchange request exceeds resource budget"
        );
        let request: ExchangeRequest =
            decode_request(deref_direct_bytebuffer(env, &request)?, size)?;
        let bytes = serde_cbor::to_vec(&build_envelope(&request))?;
        ensure!(
            bytes.len() <= MAX_RESPONSE_BYTES,
            "Exchange response exceeds resource budget"
        );
        Ok(env.byte_array_from_slice(&bytes)?.into_raw())
    })
}
