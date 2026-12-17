//! The persisted grants on document trees.

use std::io;

use jni::objects::JString;
use jni::{JValue, jni_sig, jni_str};

use super::{GRANT_FLAGS, document_uri, parse, text, with_resolver};
use crate::location::Permissions;
use crate::runtime::{Error, Runtime};

/// [`Permissions`] over `ContentResolver`'s persisted URI permissions.
#[derive(Clone, Copy, Debug)]
pub struct TreePermissions {
    runtime: &'static Runtime,
}

impl TreePermissions {
    /// The grants of the installed runtime's application.
    #[must_use]
    pub const fn new(runtime: &'static Runtime) -> Self {
        Self { runtime }
    }

    fn grant(self, method: &'static jni::strings::JNIStr, tree: &str) -> io::Result<()> {
        with_resolver(self.runtime, |env, resolver| {
            let uri = parse(env, tree)?;
            env.call_method(
                resolver,
                method,
                jni_sig!((uri: android.net.Uri, flags: jint) -> void),
                &[JValue::Object(&uri), JValue::Int(GRANT_FLAGS)],
            )?;
            Ok(())
        })
    }
}

impl Permissions for TreePermissions {
    fn take(&self, tree: &str) -> io::Result<()> {
        self.grant(jni_str!("takePersistableUriPermission"), tree)
    }

    fn release(&self, tree: &str) -> io::Result<()> {
        self.grant(jni_str!("releasePersistableUriPermission"), tree)
    }

    fn held(&self) -> io::Result<Vec<String>> {
        with_resolver(self.runtime, |env, resolver| {
            let list = env
                .call_method(
                    resolver,
                    jni_str!("getPersistedUriPermissions"),
                    jni_sig!(() -> java.util.List),
                    &[],
                )?
                .l()?;
            let size = env
                .call_method(&list, jni_str!("size"), jni_sig!(() -> jint), &[])?
                .i()?;
            let mut trees = Vec::new();
            for index in 0..size {
                let held = env.with_local_frame(8, |env| -> Result<Option<String>, Error> {
                    let permission = env
                        .call_method(
                            &list,
                            jni_str!("get"),
                            jni_sig!((index: jint) -> java.lang.Object),
                            &[JValue::Int(index)],
                        )?
                        .l()?;
                    let readable = env
                        .call_method(
                            &permission,
                            jni_str!("isReadPermission"),
                            jni_sig!(() -> boolean),
                            &[],
                        )?
                        .z()?;
                    let writable = env
                        .call_method(
                            &permission,
                            jni_str!("isWritePermission"),
                            jni_sig!(() -> boolean),
                            &[],
                        )?
                        .z()?;
                    if !(readable && writable) {
                        return Ok(None);
                    }
                    let uri = env
                        .call_method(
                            &permission,
                            jni_str!("getUri"),
                            jni_sig!(() -> android.net.Uri),
                            &[],
                        )?
                        .l()?;
                    Ok(Some(text(env, &uri)?))
                })?;
                trees.extend(held);
            }
            Ok(trees)
        })
    }

    fn root(&self, tree: &str) -> io::Result<String> {
        with_resolver(self.runtime, |env, _| {
            let uri = parse(env, tree)?;
            let id = env
                .call_static_method(
                    jni_str!("android/provider/DocumentsContract"),
                    jni_str!("getTreeDocumentId"),
                    jni_sig!((uri: android.net.Uri) -> JString),
                    &[JValue::Object(&uri)],
                )?
                .l()?;
            let id = env.cast_local::<JString<'_>>(id)?;
            let root = document_uri(env, &uri, &id)?;
            text(env, &root)
        })
        .map_err(|error| {
            if error.kind() == io::ErrorKind::Other {
                io::Error::new(io::ErrorKind::InvalidInput, error)
            } else {
                error
            }
        })
    }
}
