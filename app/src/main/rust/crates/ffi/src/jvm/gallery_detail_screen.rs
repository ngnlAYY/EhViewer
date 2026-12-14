//! V1 transport of `eh_domain::screen::gallery_detail`.
use anyhow::ensure;
use eh_domain::screen::gallery_detail::{DetailRequest, MAX_REQUEST_BYTES, build_envelope};
use jni::JNIEnv;
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jbyteArray, jint};
use jni_fn::jni_fn;

use super::{decode_request, deref_direct_bytebuffer, jni_throwing};

/// The largest encoded response: at most three effects, far below this.
const MAX_RESPONSE_BYTES: usize = 64 * 1024;

/// Plans one step of the gallery detail screen's load and toolbar and returns its
/// CBOR envelope.
#[jni_fn("com.hippo.ehviewer.bridge.screen.GalleryDetailScreenBridgeKt")]
pub fn nativeGalleryDetailScreenV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    request: JByteBuffer<'_>,
    size: jint,
) -> jbyteArray {
    jni_throwing(&mut env, |env| {
        ensure!(
            usize::try_from(size).is_ok_and(|size| size <= MAX_REQUEST_BYTES),
            "Gallery detail request exceeds resource budget"
        );
        let request: DetailRequest = decode_request(deref_direct_bytebuffer(env, &request)?, size)?;
        let bytes = serde_cbor::to_vec(&build_envelope(&request))?;
        ensure!(
            bytes.len() <= MAX_RESPONSE_BYTES,
            "Gallery detail response exceeds resource budget"
        );
        Ok(env.byte_array_from_slice(&bytes)?.into_raw())
    })
}
