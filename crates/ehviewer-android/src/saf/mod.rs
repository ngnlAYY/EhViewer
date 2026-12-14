//! The Storage Access Framework through JNI: document trees the user
//! granted, reached through `ContentResolver` and `DocumentsContract`.

mod permissions;
mod store;

use std::io;
use std::sync::Arc;

use ehviewer_spider::storage::Downloads;
use jni::objects::{JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};

pub use permissions::TreePermissions;
pub use store::ContentStore;

use crate::documents::{DocumentDownloads, DocumentLocation, DownloadRecords, FileStore};
use crate::location::Location;
use crate::runtime::{Error, Runtime};

/// The flags of a persistable grant: read and write.
const GRANT_FLAGS: i32 = 3;

/// The download directories of a location: plain paths are read through the
/// file system, a tree through the content resolver.
#[must_use]
pub fn downloads<R: DownloadRecords + 'static>(
    runtime: &'static Runtime,
    location: &Location,
    records: Arc<R>,
) -> Arc<dyn Downloads> {
    match location {
        Location::Directory(_) => Arc::new(DocumentDownloads::new(
            Arc::new(FileStore),
            location.root(),
            records,
        )),
        Location::Tree(_) => Arc::new(DocumentDownloads::new(
            Arc::new(ContentStore::new(runtime)),
            location.root(),
            records,
        )),
    }
}

/// The download directories of a location, as the download manager reads
/// them: plain paths are read through the file system, a tree through the
/// content resolver.
#[must_use]
pub fn download_location(
    runtime: &'static Runtime,
    location: &Location,
) -> Arc<dyn ehviewer_download::Location> {
    match location {
        Location::Directory(_) => {
            Arc::new(DocumentLocation::new(Arc::new(FileStore), location.root()))
        }
        Location::Tree(_) => Arc::new(DocumentLocation::new(
            Arc::new(ContentStore::new(runtime)),
            location.root(),
        )),
    }
}

pub(crate) fn io_error(error: Error) -> io::Error {
    io::Error::new(error.kind(), error)
}

/// The `ContentResolver` of the application context, run on an attached
/// thread.
pub(crate) fn with_resolver<T>(
    runtime: &Runtime,
    call: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Result<T, Error>,
) -> io::Result<T> {
    runtime
        .with_env(|env, context| {
            let resolver = env
                .call_method(
                    context,
                    jni_str!("getContentResolver"),
                    jni_sig!(() -> android.content.ContentResolver),
                    &[],
                )?
                .l()?;
            call(env, &resolver)
        })
        .map_err(io_error)
}

/// `Uri.parse`.
pub(crate) fn parse<'local>(env: &mut Env<'local>, uri: &str) -> Result<JObject<'local>, Error> {
    let text = env.new_string(uri)?;
    Ok(env
        .call_static_method(
            jni_str!("android/net/Uri"),
            jni_str!("parse"),
            jni_sig!((uri: JString) -> android.net.Uri),
            &[JValue::Object(&text)],
        )?
        .l()?)
}

/// `Uri.toString`.
pub(crate) fn text(env: &mut Env<'_>, uri: &JObject<'_>) -> Result<String, Error> {
    let text = env
        .call_method(uri, jni_str!("toString"), jni_sig!(() -> JString), &[])?
        .l()?;
    let text = env.cast_local::<JString<'_>>(text)?;
    Ok(text.try_to_string(env)?)
}

/// A string result that may be null.
fn optional_text(env: &mut Env<'_>, object: JObject<'_>) -> Result<Option<String>, Error> {
    if object.is_null() {
        return Ok(None);
    }
    let text = env.cast_local::<JString<'_>>(object)?;
    Ok(Some(text.try_to_string(env)?))
}

/// `DocumentsContract.buildDocumentUriUsingTree` of the document `id` in the
/// tree of `tree`.
fn document_uri<'local>(
    env: &mut Env<'local>,
    tree: &JObject<'_>,
    id: &JString<'_>,
) -> Result<JObject<'local>, Error> {
    Ok(env
        .call_static_method(
            jni_str!("android/provider/DocumentsContract"),
            jni_str!("buildDocumentUriUsingTree"),
            jni_sig!((tree: android.net.Uri, id: JString) -> android.net.Uri),
            &[JValue::Object(tree), JValue::Object(id)],
        )?
        .l()?)
}
