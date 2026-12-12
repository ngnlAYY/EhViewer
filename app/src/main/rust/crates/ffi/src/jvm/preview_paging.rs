//! Detail preview paging windows without Paging objects, cache maps or HTTP.
use super::jni_throwing;
use anyhow::{anyhow, ensure};
use eh_domain::preview_paging::{self, PagingError};
use jni::{
    JNIEnv,
    objects::{JClass, JIntArray},
    sys::{jint, jintArray},
};
use jni_fn::jni_fn;

fn frame(env: &JNIEnv<'_>, facts: &JIntArray<'_>) -> anyhow::Result<Vec<i32>> {
    let size = usize::try_from(env.get_array_length(facts)?)?;
    ensure!(size <= preview_paging::MAX_FACTS, "Request exceeds limit");
    let mut values = vec![0; size];
    env.get_int_array_region(facts, 0, &mut values)?;
    Ok(values)
}

fn int_array(env: &JNIEnv<'_>, values: &[i32]) -> anyhow::Result<jintArray> {
    let result = env.new_int_array(i32::try_from(values.len())?)?;
    env.set_int_array_region(&result, 0, values)?;
    Ok(result.into_raw())
}

/// Execute one bounded preview paging operation; division by zero keeps the JVM exception type.
#[jni_fn("com.hippo.ehviewer.bridge.gallery.PreviewPagingBridgeKt")]
pub fn nativePreviewPagingV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    operation: jint,
    facts: JIntArray<'_>,
) -> jintArray {
    jni_throwing(&mut env, |env| {
        let values = frame(env, &facts)?;
        match preview_paging::plan(operation, &values) {
            Ok(plan) => int_array(env, &plan),
            Err(PagingError::DivideByZero) => {
                env.throw_new(
                    "java/lang/ArithmeticException",
                    PagingError::DivideByZero.message(),
                )?;
                Ok(std::ptr::null_mut())
            }
            Err(error) => Err(anyhow!(error.message())),
        }
    })
}
