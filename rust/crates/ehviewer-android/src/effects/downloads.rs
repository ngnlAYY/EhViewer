//! The system download manager.

use ehviewer_effects::port::Error as EffectError;
use jni::{JValue, jni_sig, jni_str};

use super::Android;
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
            jni_sig!("(Landroid/net/Uri;)V"),
            &[JValue::Object(&uri)],
        )?;
        let directory = env.new_string(DOWNLOADS)?;
        let path = env.new_string(path)?;
        env.call_method(
            &request,
            jni_str!("setDestinationInExternalPublicDir"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/app/DownloadManager$Request;"),
            &[JValue::Object(&directory), JValue::Object(&path)],
        )?;
        env.call_method(
            &request,
            jni_str!("setNotificationVisibility"),
            jni_sig!("(I)Landroid/app/DownloadManager$Request;"),
            &[JValue::Int(NOTIFY_COMPLETED)],
        )?;
        let service = env.new_string("download")?;
        let manager = env
            .call_method(
                activity,
                jni_str!("getSystemService"),
                jni_sig!((name: JString) -> java.lang.Object),
                &[JValue::Object(&service)],
            )?
            .l()?;
        env.call_method(
            &manager,
            jni_str!("enqueue"),
            jni_sig!("(Landroid/app/DownloadManager$Request;)J"),
            &[JValue::Object(&request)],
        )?;
        Ok(())
    })
}
