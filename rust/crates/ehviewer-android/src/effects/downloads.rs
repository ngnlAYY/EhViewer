//! The system download manager.

use ehviewer_effects::port::Error as EffectError;
use jni::{JValue, jni_sig, jni_str};

use super::Android;
use crate::framework::system_service;
use crate::saf::parse;

/// `Environment.DIRECTORY_DOWNLOADS`.
const DOWNLOADS: &str = "Download";

/// `DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED`.
const NOTIFY_COMPLETED: i32 = 1;

/// Enqueues `url` to be stored at `path` below the shared downloads
/// directory; the notification shows once the download is complete.
pub(super) fn queue(android: &Android, url: &str, path: &str) -> Result<(), EffectError> {
    android.activity("queue download", |env, activity| {
        let uri = parse(env, url)?;
        let request = env.new_object(
            jni_str!("android/app/DownloadManager$Request"),
            jni_sig!((uri: android.net.Uri) -> void),
            &[JValue::Object(&uri)],
        )?;
        let directory = env.new_string(DOWNLOADS)?;
        let path = env.new_string(path)?;
        env.call_method(
            &request,
            jni_str!("setDestinationInExternalPublicDir"),
            jni_sig!((text: JString, text2: JString) -> android.app.DownloadManager::Request),
            &[JValue::Object(&directory), JValue::Object(&path)],
        )?;
        env.call_method(
            &request,
            jni_str!("setNotificationVisibility"),
            jni_sig!((value: jint) -> android.app.DownloadManager::Request),
            &[JValue::Int(NOTIFY_COMPLETED)],
        )?;
        let manager = system_service(env, activity, "download")?;
        env.call_method(
            &manager,
            jni_str!("enqueue"),
            jni_sig!((request: android.app.DownloadManager::Request) -> jlong),
            &[JValue::Object(&request)],
        )?;
        Ok(())
    })
}
