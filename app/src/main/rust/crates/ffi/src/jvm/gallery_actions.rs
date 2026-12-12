//! Comment/tag action plans and comment anchors; Android keeps dialogs, resources and HTTP.
use super::jni_throwing;
use anyhow::{anyhow, ensure};
use eh_domain::gallery_actions;
use jni::{
    JNIEnv,
    objects::{JByteArray, JCharArray, JClass, JIntArray, JLongArray},
    sys::{jint, jintArray},
};
use jni_fn::jni_fn;

fn frame(env: &JNIEnv<'_>, facts: &JIntArray<'_>) -> anyhow::Result<Vec<i32>> {
    let size = usize::try_from(env.get_array_length(facts)?)?;
    ensure!(size <= gallery_actions::MAX_FACTS, "Request exceeds limit");
    let mut values = vec![0; size];
    env.get_int_array_region(facts, 0, &mut values)?;
    Ok(values)
}

fn int_array(env: &JNIEnv<'_>, values: &[i32]) -> anyhow::Result<jintArray> {
    let result = env.new_int_array(i32::try_from(values.len())?)?;
    env.set_int_array_region(&result, 0, values)?;
    Ok(result.into_raw())
}

/// Execute one bounded comment or tag action plan.
#[jni_fn("com.hippo.ehviewer.bridge.gallery.GalleryActionsBridgeKt")]
pub fn nativeGalleryActionsV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    operation: jint,
    facts: JIntArray<'_>,
) -> jintArray {
    jni_throwing(&mut env, |env| {
        let values = frame(env, &facts)?;
        let plan =
            gallery_actions::plan(operation, &values).map_err(|error| anyhow!(error.message()))?;
        int_array(env, &plan)
    })
}

/// Resolve a clicked comment URL to not-an-anchor (-2), missing (-1) or the first list index.
#[jni_fn("com.hippo.ehviewer.bridge.gallery.GalleryActionsBridgeKt")]
pub fn nativeCommentAnchorV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    url: JCharArray<'_>,
    digits: JByteArray<'_>,
    ids: JLongArray<'_>,
) -> jint {
    jni_throwing(&mut env, |env| {
        let size = usize::try_from(env.get_array_length(&url)?)?;
        let count = usize::try_from(env.get_array_length(&ids)?)?;
        ensure!(
            size <= gallery_actions::MAX_TEXT
                && usize::try_from(env.get_array_length(&digits)?)? == size
                && count <= gallery_actions::MAX_IDS,
            "Invalid comment anchor observations"
        );
        let mut units = vec![0; size];
        env.get_char_array_region(&url, 0, &mut units)?;
        let mut values = vec![0; count];
        env.get_long_array_region(&ids, 0, &mut values)?;
        let digits = env.convert_byte_array(&digits)?;
        gallery_actions::comment_anchor(&units, &digits, &values)
            .map_err(|error| anyhow!(error.message()))
    })
}
