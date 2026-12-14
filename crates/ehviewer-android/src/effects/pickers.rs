//! The pickers and the permission requests: activity results registered on
//! the main activity, answered through `EffectResult`.

use ehviewer_effects::event::{Event, Ticket};
use ehviewer_effects::port::Outcome;
use ehviewer_effects::request::Permission;
use jni::objects::JObject;
use jni::strings::JNIStr;
use jni::{Env, JValue, jni_sig, jni_str};

use super::Android;
use crate::runtime::{Error, Runtime};

/// `PackageManager.PERMISSION_GRANTED`.
const PERMISSION_GRANTED: i32 = 0;

/// What a picker asks.
pub(super) enum Contract {
    /// `OpenDocumentTree`.
    Directory,
    /// `CreateDocument` of `mime`, suggesting `name`.
    CreateDocument { name: String, mime: String },
    /// `GetContent` of `mime`.
    OpenDocument { mime: String },
    /// `PickVisualMedia` of images.
    Image,
}

/// Opens a picker; its answer is a `Picked` event, `Unavailable` when no
/// screen takes it.
pub(super) fn pick(android: &Android, contract: Contract) -> Outcome {
    let runtime = android.runtime;
    android.started("pick", move |env, activity, ticket| {
        let (contract, input) = match &contract {
            Contract::Directory => (
                new_contract(
                    env,
                    runtime,
                    jni_str!(
                        "androidx.activity.result.contract.ActivityResultContracts$OpenDocumentTree"
                    ),
                    None,
                )?,
                JObject::null(),
            ),
            Contract::CreateDocument { name, mime } => (
                new_contract(
                    env,
                    runtime,
                    jni_str!(
                        "androidx.activity.result.contract.ActivityResultContracts$CreateDocument"
                    ),
                    Some(mime),
                )?,
                JObject::from(env.new_string(name)?),
            ),
            Contract::OpenDocument { mime } => (
                new_contract(
                    env,
                    runtime,
                    jni_str!(
                        "androidx.activity.result.contract.ActivityResultContracts$GetContent"
                    ),
                    None,
                )?,
                JObject::from(env.new_string(mime)?),
            ),
            Contract::Image => (
                new_contract(
                    env,
                    runtime,
                    jni_str!(
                        "androidx.activity.result.contract.ActivityResultContracts$PickVisualMedia"
                    ),
                    None,
                )?,
                image_request(env, runtime)?,
            ),
        };
        launch(env, runtime, activity, ticket, &contract, &input)
    })
}

/// Asks for `permission`; the answer is a `PermissionAnswered` event, at once
/// when it is granted already.
pub(super) fn request(android: &Android, permission: Permission) -> Outcome {
    if granted(android, permission) {
        return android.answered(|ticket| Event::PermissionAnswered {
            ticket,
            granted: true,
        });
    }
    let runtime = android.runtime;
    android.started("request permission", move |env, activity, ticket| {
        let contract = new_contract(
            env,
            runtime,
            jni_str!("androidx.activity.result.contract.ActivityResultContracts$RequestPermission"),
            None,
        )?;
        let input = env.new_string(permission.name())?;
        launch(env, runtime, activity, ticket, &contract, &input)
    })
}

/// Whether `permission` is granted. Notifications need no permission before
/// the API level that introduced it.
pub(super) fn granted(android: &Android, permission: Permission) -> bool {
    if permission == Permission::Notifications && !android.sdk.requests_notification_permission() {
        return true;
    }
    android
        .runtime
        .with_env(|env, context| {
            let class = android
                .runtime
                .load_class(env, jni_str!("androidx.core.content.ContextCompat"))?;
            let name = env.new_string(permission.name())?;
            let state = env
                .call_static_method(
                    &class,
                    jni_str!("checkSelfPermission"),
                    jni_sig!((context: android.content.Context, permission: JString) -> jint),
                    &[JValue::Object(context), JValue::Object(&name)],
                )?
                .i()?;
            Ok::<_, Error>(state == PERMISSION_GRANTED)
        })
        .unwrap_or_else(|error| {
            log::warn!("check permission: {error}");
            false
        })
}

/// A contract of `ActivityResultContracts`; `CreateDocument` takes the MIME
/// type.
fn new_contract<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    name: &JNIStr,
    mime: Option<&String>,
) -> Result<JObject<'local>, Error> {
    let class = runtime.load_class(env, name)?;
    Ok(match mime {
        Some(mime) => {
            let mime = env.new_string(mime)?;
            env.new_object(
                &class,
                jni_sig!("(Ljava/lang/String;)V"),
                &[JValue::Object(&mime)],
            )?
        }
        None => env.new_object(&class, jni_sig!("()V"), &[])?,
    })
}

/// A `PickVisualMediaRequest` for images only.
fn image_request<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
) -> Result<JObject<'local>, Error> {
    let only = runtime.load_class(
        env,
        jni_str!(
            "androidx.activity.result.contract.ActivityResultContracts$PickVisualMedia$ImageOnly"
        ),
    )?;
    let image = env
        .get_static_field(
            &only,
            jni_str!("INSTANCE"),
            jni_sig!("Landroidx/activity/result/contract/ActivityResultContracts$PickVisualMedia$ImageOnly;"),
        )?
        .l()?;
    let builder_class = runtime.load_class(
        env,
        jni_str!("androidx.activity.result.PickVisualMediaRequest$Builder"),
    )?;
    let builder = env.new_object(&builder_class, jni_sig!("()V"), &[])?;
    env.call_method(
        &builder,
        jni_str!("setMediaType"),
        jni_sig!("(Landroidx/activity/result/contract/ActivityResultContracts$PickVisualMedia$VisualMediaType;)Landroidx/activity/result/PickVisualMediaRequest$Builder;"),
        &[JValue::Object(&image)],
    )?;
    Ok(env
        .call_method(
            &builder,
            jni_str!("build"),
            jni_sig!("()Landroidx/activity/result/PickVisualMediaRequest;"),
            &[],
        )?
        .l()?)
}

/// Registers `contract` on the activity's result registry with a callback of
/// the ticket and launches it with `input`.
fn launch(
    env: &mut Env<'_>,
    runtime: &Runtime,
    activity: &JObject<'_>,
    ticket: Ticket,
    contract: &JObject<'_>,
    input: &JObject<'_>,
) -> Result<(), Error> {
    let registry = env
        .call_method(
            activity,
            jni_str!("getActivityResultRegistry"),
            jni_sig!("()Landroidx/activity/result/ActivityResultRegistry;"),
            &[],
        )?
        .l()?;
    let class = runtime.load_class(
        env,
        jni_str!("moe.tarsin.ehviewer.rust.prototype.EffectResult"),
    )?;
    let callback = env.new_object(
        &class,
        jni_sig!((ticket: jlong) -> void),
        &[JValue::Long(
            i64::try_from(ticket.number()).unwrap_or_default(),
        )],
    )?;
    let key = env.new_string(format!("ehviewer-effect#{}", ticket.number()))?;
    let launcher = env
        .call_method(
            &registry,
            jni_str!("register"),
            jni_sig!("(Ljava/lang/String;Landroidx/activity/result/contract/ActivityResultContract;Landroidx/activity/result/ActivityResultCallback;)Landroidx/activity/result/ActivityResultLauncher;"),
            &[
                JValue::Object(&key),
                JValue::Object(contract),
                JValue::Object(&callback),
            ],
        )?
        .l()?;
    env.call_method(
        &callback,
        jni_str!("bind"),
        jni_sig!("(Landroidx/activity/result/ActivityResultLauncher;)V"),
        &[JValue::Object(&launcher)],
    )?;
    env.call_method(
        &launcher,
        jni_str!("launch"),
        jni_sig!("(Ljava/lang/Object;)V"),
        &[JValue::Object(input)],
    )?;
    Ok(())
}
