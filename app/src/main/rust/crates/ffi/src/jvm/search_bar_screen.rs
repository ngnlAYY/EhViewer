//! V1 transport of `eh_domain::screen::search_bar`.
use anyhow::ensure;
use eh_domain::screen::search_bar::{MAX_REQUEST_BYTES, SearchBarRequest, build_envelope};
use jni::JNIEnv;
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jbyteArray, jint};
use jni_fn::jni_fn;

use super::{decode_request, deref_direct_bytebuffer, jni_throwing};

/// The largest encoded response: the state and the view each hold the
/// suggestions once, so twice the largest request, and a little more.
const MAX_RESPONSE_BYTES: usize = 2 * MAX_REQUEST_BYTES + 64 * 1024;

/// Applies one search bar action and returns its CBOR envelope.
#[jni_fn("com.hippo.ehviewer.bridge.screen.SearchBarScreenBridgeKt")]
pub fn nativeSearchBarScreenV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    request: JByteBuffer<'_>,
    size: jint,
) -> jbyteArray {
    jni_throwing(&mut env, |env| {
        ensure!(
            usize::try_from(size).is_ok_and(|size| size <= MAX_REQUEST_BYTES),
            "Search bar request exceeds resource budget"
        );
        let request: SearchBarRequest =
            decode_request(deref_direct_bytebuffer(env, &request)?, size)?;
        let bytes = serde_cbor::to_vec(&build_envelope(&request))?;
        ensure!(
            bytes.len() <= MAX_RESPONSE_BYTES,
            "Search bar response exceeds resource budget"
        );
        Ok(env.byte_array_from_slice(&bytes)?.into_raw())
    })
}
