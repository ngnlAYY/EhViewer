//! The Storage Access Framework through JNI: document trees the user
//! granted, reached through `ContentResolver` and `DocumentsContract`.

mod permissions;
mod store;

use std::io;
use std::sync::Arc;

use ehviewer_download::HostLocation;
use jni::objects::{JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};

pub use permissions::TreePermissions;
pub use store::ContentStore;

use crate::documents::DocumentLocation;
use crate::framework::java_string;
use crate::location::Location;
use crate::runtime::{Error, Runtime};

/// The flags of a persistable grant: read and write.
const GRANT_FLAGS: i32 = 3;

/// The download directories of a location, as the download manager reads
/// them: plain paths through the file system, a tree through the content
/// resolver.
#[must_use]
pub fn download_location(
    runtime: &'static Runtime,
    location: &Location,
) -> Arc<dyn ehviewer_download::Location> {
    match location {
        Location::Directory(path) => Arc::new(HostLocation::new(path.clone())),
        Location::Tree(tree) => Arc::new(DocumentLocation::new(
            Arc::new(ContentStore::new(runtime)),
            tree.root.clone(),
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
    Ok(java_string(env, text)?)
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
