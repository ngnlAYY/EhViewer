//! Rating buckets, archive option labels and download sort flags; Android keeps resources.
use super::jni_throwing;
use anyhow::{anyhow, ensure};
use eh_domain::display_rules::{self, DisplayError};
use jni::{
    JNIEnv,
    objects::{JClass, JIntArray},
    sys::{jint, jintArray},
};
use jni_fn::jni_fn;

fn frame(env: &JNIEnv<'_>, facts: &JIntArray<'_>) -> anyhow::Result<Vec<i32>> {
    let size = usize::try_from(env.get_array_length(facts)?)?;
    ensure!(size <= display_rules::MAX_FACTS, "Request exceeds limit");
    let mut values = vec![0; size];
    env.get_int_array_region(facts, 0, &mut values)?;
    Ok(values)
}

fn int_array(env: &JNIEnv<'_>, values: &[i32]) -> anyhow::Result<jintArray> {
    let result = env.new_int_array(i32::try_from(values.len())?)?;
    env.set_int_array_region(&result, 0, values)?;
    Ok(result.into_raw())
}

/// Execute one bounded display rule; a `NaN` rating keeps Kotlin's exception type.
#[jni_fn("com.hippo.ehviewer.bridge.DisplayRulesBridgeKt")]
pub fn nativeDisplayRulesV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    operation: jint,
    facts: JIntArray<'_>,
) -> jintArray {
    jni_throwing(&mut env, |env| {
        let values = frame(env, &facts)?;
        match display_rules::plan(operation, &values) {
            Ok(plan) => int_array(env, &plan),
            Err(DisplayError::NotANumber) => {
                env.throw_new(
                    "java/lang/IllegalArgumentException",
                    DisplayError::NotANumber.message(),
                )?;
                Ok(std::ptr::null_mut())
            }
            Err(error) => Err(anyhow!(error.message())),
        }
    })
}
