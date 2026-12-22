//! `DocumentsContract` and `ContentResolver` as a [`DocumentStore`].

use std::fs::File;
use std::io::{self, Write};
use std::os::fd::{FromRawFd, RawFd};

use ehviewer_spider::storage::ReadSeek;
use jni::objects::{JObject, JObjectArray, JString};
use jni::{Env, JValue, jni_sig, jni_str};

use super::{document_uri, parse, text, with_resolver};
use crate::documents::{DocumentStore, Entry, Kind, encode_uri_segment};
use crate::framework::optional_java_string;
use crate::runtime::{Error, Runtime};

/// `Document.MIME_TYPE_DIR`.
const DIRECTORY_MIME: &str = "vnd.android.document/directory";

/// The documents of a granted tree, reached through the content resolver of
/// the application context. Identifiers are document URIs.
#[derive(Clone, Copy, Debug)]
pub struct ContentStore {
    runtime: &'static Runtime,
}

impl ContentStore {
    /// The store of the installed runtime.
    #[must_use]
    pub const fn new(runtime: &'static Runtime) -> Self {
        Self { runtime }
    }

    /// Opens a document as a file; the descriptor is detached from the
    /// `ParcelFileDescriptor` and owned by the returned file.
    pub(crate) fn open(self, document: &str, mode: &str) -> io::Result<File> {
        let descriptor = with_resolver(self.runtime, |env, resolver| {
            let uri = parse(env, document)?;
            let mode = env.new_string(mode)?;
            let parcel = env
                .call_method(
                    resolver,
                    jni_str!("openFileDescriptor"),
                    jni_sig!((uri: android.net.Uri, mode: JString) -> android.os.ParcelFileDescriptor),
                    &[JValue::Object(&uri), JValue::Object(&mode)],
                )?
                .l()?;
            if parcel.is_null() {
                return Ok(None);
            }
            let descriptor = env
                .call_method(&parcel, jni_str!("detachFd"), jni_sig!(() -> jint), &[])?
                .i()?;
            Ok(Some(descriptor))
        })?
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the provider has no such file"))?;
        Ok(file_of(descriptor))
    }

    /// `OpenableColumns.DISPLAY_NAME` of `document`; `None` when its provider
    /// names none.
    pub(crate) fn display_name(self, document: &str) -> io::Result<Option<String>> {
        with_resolver(self.runtime, |env, resolver| {
            let uri = parse(env, document)?;
            let cursor = query(env, resolver, &uri, &["_display_name"])?;
            if cursor.is_null() {
                return Ok(None);
            }
            let found = env
                .call_method(
                    &cursor,
                    jni_str!("moveToFirst"),
                    jni_sig!(() -> boolean),
                    &[],
                )?
                .z()?;
            let name = if found {
                column(env, &cursor, 0)
            } else {
                Ok(None)
            };
            close(env, &cursor)?;
            name
        })
    }
}

#[allow(
    unsafe_code,
    reason = "takes ownership of the descriptor detached from a ParcelFileDescriptor"
)]
fn file_of(descriptor: RawFd) -> File {
    // SAFETY: `detachFd` hands over a descriptor that nothing else owns or
    // closes: the `ParcelFileDescriptor` it came from no longer holds it.
    unsafe { File::from_raw_fd(descriptor) }
}

fn string_array<'local>(
    env: &mut Env<'local>,
    items: &[&str],
) -> Result<JObjectArray<'local, JString<'local>>, Error> {
    let array = JObjectArray::<JString<'_>>::new(env, items.len(), JString::null())?;
    for (index, item) in items.iter().enumerate() {
        let item = env.new_string(item)?;
        array.set_element(env, index, &item)?;
    }
    Ok(array)
}

/// `ContentResolver.query` with a projection and nothing else.
fn query<'local>(
    env: &mut Env<'local>,
    resolver: &JObject<'_>,
    uri: &JObject<'_>,
    columns: &[&str],
) -> Result<JObject<'local>, Error> {
    let projection = string_array(env, columns)?;
    let none = JObject::null();
    Ok(env
        .call_method(
            resolver,
            jni_str!("query"),
            jni_sig!(
                (
                    uri: android.net.Uri,
                    projection: java.lang.String[],
                    selection: JString,
                    args: java.lang.String[],
                    order: JString,
                ) -> android.database.Cursor
            ),
            &[
                JValue::Object(uri),
                JValue::Object(&projection),
                JValue::Object(&none),
                JValue::Object(&none),
                JValue::Object(&none),
            ],
        )?
        .l()?)
}

fn column(env: &mut Env<'_>, cursor: &JObject<'_>, index: i32) -> Result<Option<String>, Error> {
    let value = env
        .call_method(
            cursor,
            jni_str!("getString"),
            jni_sig!((index: jint) -> JString),
            &[JValue::Int(index)],
        )?
        .l()?;
    Ok(optional_java_string(env, value)?)
}

fn close(env: &mut Env<'_>, cursor: &JObject<'_>) -> Result<(), Error> {
    env.call_method(cursor, jni_str!("close"), jni_sig!(() -> void), &[])?;
    Ok(())
}

fn refused(what: &str) -> io::Error {
    io::Error::other(format!("the provider refused to {what}"))
}

/// The text every document address of the tree of `parent` starts with: the
/// address of a one-letter identifier without that letter.
fn document_prefix(env: &mut Env<'_>, parent: &JObject<'_>) -> Result<String, Error> {
    let placeholder = env.new_string("x")?;
    let uri = document_uri(env, parent, &placeholder)?;
    let mut prefix = text(env, &uri)?;
    prefix.pop();
    Ok(prefix)
}

/// Reads the rows of a children cursor: identifier, display name, MIME type.
/// The entry of a row is the address `prefix` starts, ending in its
/// identifier.
fn rows(env: &mut Env<'_>, cursor: &JObject<'_>, prefix: &str) -> Result<Vec<Entry>, Error> {
    let mut entries = Vec::new();
    while env
        .call_method(cursor, jni_str!("moveToNext"), jni_sig!(() -> boolean), &[])?
        .z()?
    {
        let entry = env.with_local_frame(16, |env| -> Result<Option<Entry>, Error> {
            let (Some(id), Some(name), Some(mime)) = (
                column(env, cursor, 0)?,
                column(env, cursor, 1)?,
                column(env, cursor, 2)?,
            ) else {
                return Ok(None);
            };
            let mut address = prefix.to_owned();
            encode_uri_segment(&mut address, &id);
            Ok(Some(Entry {
                name,
                id: address,
                kind: if mime == DIRECTORY_MIME {
                    Kind::Directory
                } else {
                    Kind::File
                },
            }))
        })?;
        entries.extend(entry);
    }
    Ok(entries)
}

impl DocumentStore for ContentStore {
    fn children(&self, directory: &str) -> io::Result<Vec<Entry>> {
        with_resolver(self.runtime, |env, resolver| {
            let parent = parse(env, directory)?;
            let id = env
                .call_static_method(
                    jni_str!("android/provider/DocumentsContract"),
                    jni_str!("getDocumentId"),
                    jni_sig!((uri: android.net.Uri) -> JString),
                    &[JValue::Object(&parent)],
                )?
                .l()?;
            let list = env
                .call_static_method(
                    jni_str!("android/provider/DocumentsContract"),
                    jni_str!("buildChildDocumentsUriUsingTree"),
                    jni_sig!((tree: android.net.Uri, id: JString) -> android.net.Uri),
                    &[JValue::Object(&parent), JValue::Object(&id)],
                )?
                .l()?;
            let cursor = query(
                env,
                resolver,
                &list,
                &["document_id", "_display_name", "mime_type"],
            )?;
            if cursor.is_null() {
                return Ok(None);
            }
            let entries =
                document_prefix(env, &parent).and_then(|prefix| rows(env, &cursor, &prefix));
            close(env, &cursor)?;
            entries.map(Some)
        })?
        .ok_or_else(|| refused("list the directory"))
    }

    fn is_directory(&self, document: &str) -> bool {
        with_resolver(self.runtime, |env, resolver| {
            let uri = parse(env, document)?;
            let cursor = query(env, resolver, &uri, &["mime_type"])?;
            if cursor.is_null() {
                return Ok(false);
            }
            let found = env
                .call_method(
                    &cursor,
                    jni_str!("moveToFirst"),
                    jni_sig!(() -> boolean),
                    &[],
                )?
                .z()?;
            let mime = if found {
                column(env, &cursor, 0)
            } else {
                Ok(None)
            };
            close(env, &cursor)?;
            Ok(mime?.is_some_and(|mime| mime == DIRECTORY_MIME))
        })
        .unwrap_or(false)
    }

    fn create_file(&self, directory: &str, name: &str, mime: &str) -> io::Result<String> {
        create(self.runtime, directory, name, mime)
    }

    fn create_directory(&self, directory: &str, name: &str) -> io::Result<String> {
        create(self.runtime, directory, name, DIRECTORY_MIME)
    }

    fn rename(&self, document: &str, name: &str) -> io::Result<String> {
        with_resolver(self.runtime, |env, resolver| {
            let uri = parse(env, document)?;
            let name = env.new_string(name)?;
            let renamed = env
                .call_static_method(
                    jni_str!("android/provider/DocumentsContract"),
                    jni_str!("renameDocument"),
                    jni_sig!(
                        (
                            resolver: android.content.ContentResolver,
                            uri: android.net.Uri,
                            name: JString,
                        ) -> android.net.Uri
                    ),
                    &[
                        JValue::Object(resolver),
                        JValue::Object(&uri),
                        JValue::Object(&name),
                    ],
                )?
                .l()?;
            if renamed.is_null() {
                return Ok(None);
            }
            text(env, &renamed).map(Some)
        })?
        .ok_or_else(|| refused("rename the document"))
    }

    fn delete(&self, document: &str) -> io::Result<()> {
        let deleted = with_resolver(self.runtime, |env, resolver| {
            let uri = parse(env, document)?;
            Ok(env
                .call_static_method(
                    jni_str!("android/provider/DocumentsContract"),
                    jni_str!("deleteDocument"),
                    jni_sig!(
                        (
                            resolver: android.content.ContentResolver,
                            uri: android.net.Uri,
                        ) -> boolean
                    ),
                    &[JValue::Object(resolver), JValue::Object(&uri)],
                )?
                .z()?)
        })?;
        if deleted {
            Ok(())
        } else {
            Err(refused("delete the document"))
        }
    }

    fn reader(&self, document: &str) -> io::Result<Box<dyn ReadSeek>> {
        Ok(Box::new(self.open(document, "r")?))
    }

    /// A provider may answer with a pipe, which cannot seek.
    fn file(&self, document: &str) -> io::Result<Option<File>> {
        let file = self.open(document, "r")?;
        Ok(file.metadata()?.is_file().then_some(file))
    }

    fn writer(&self, document: &str) -> io::Result<Box<dyn Write + Send>> {
        Ok(Box::new(self.open(document, "wt")?))
    }
}

/// `DocumentsContract.createDocument`.
fn create(runtime: &Runtime, directory: &str, name: &str, mime: &str) -> io::Result<String> {
    with_resolver(runtime, |env, resolver| {
        let parent = parse(env, directory)?;
        let mime = env.new_string(mime)?;
        let name = env.new_string(name)?;
        let created = env
            .call_static_method(
                jni_str!("android/provider/DocumentsContract"),
                jni_str!("createDocument"),
                jni_sig!(
                    (
                        resolver: android.content.ContentResolver,
                        parent: android.net.Uri,
                        mime: JString,
                        name: JString,
                    ) -> android.net.Uri
                ),
                &[
                    JValue::Object(resolver),
                    JValue::Object(&parent),
                    JValue::Object(&mime),
                    JValue::Object(&name),
                ],
            )?
            .l()?;
        if created.is_null() {
            return Ok(None);
        }
        text(env, &created).map(Some)
    })?
    .ok_or_else(|| refused("create the document"))
}
