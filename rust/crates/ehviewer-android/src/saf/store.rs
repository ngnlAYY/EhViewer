//! `DocumentsContract` and `ContentResolver` as a [`DocumentStore`].

use std::fs::File;
use std::io::{self, Write};
use std::os::fd::{BorrowedFd, FromRawFd, RawFd};

use ehviewer_effects::document::DocumentWriter;
use ehviewer_spider::storage::ReadSeek;
use jni::objects::{JObject, JObjectArray, JString};
use jni::refs::Global;
use jni::{Env, JValue, jni_sig, jni_str};

use super::{document_uri, io_error, parse, text, with_resolver};
use crate::documents::{DocumentStore, Entry, Kind, encode_uri_segment};
use crate::framework::{after, optional_java_string};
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

    /// Opens a document for reading; the descriptor is detached from the
    /// `ParcelFileDescriptor` and owned by the returned file.
    pub(crate) fn open(self, document: &str) -> io::Result<File> {
        let descriptor = with_resolver(self.runtime, |env, resolver| {
            let Some(parcel) = open_parcel(env, resolver, document, "r")? else {
                return Ok(None);
            };
            let descriptor = env
                .call_method(&parcel, jni_str!("detachFd"), jni_sig!(() -> jint), &[])?
                .i()?;
            Ok(Some(descriptor))
        })?
        .ok_or_else(no_such_file)?;
        Ok(file_of(descriptor))
    }

    /// Opens a document for writing, replacing its content. The
    /// `ParcelFileDescriptor` is kept and closed after the file: a provider
    /// that watches it stores the document only then, and detaching the
    /// descriptor would tell it the writing failed before it began.
    pub(crate) fn create_writer(self, document: &str) -> io::Result<DocumentWriter> {
        let (file, parcel) = with_resolver(self.runtime, |env, resolver| {
            let Some(parcel) = open_parcel(env, resolver, document, "wt")? else {
                return Ok(None);
            };
            let descriptor = env
                .call_method(&parcel, jni_str!("getFd"), jni_sig!(() -> jint), &[])?
                .i()?;
            let file = duplicate(descriptor);
            Ok(Some((file, env.new_global_ref(&parcel)?)))
        })?
        .ok_or_else(no_such_file)?;
        let runtime = self.runtime;
        match file {
            Ok(file) => Ok(DocumentWriter::new(file, move |whole| {
                close_parcel(runtime, &parcel, whole)
            })),
            Err(error) => {
                // The failure to duplicate is the one to report.
                let _ = close_parcel(runtime, &parcel, false);
                Err(error)
            }
        }
    }
}

fn no_such_file() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "the provider has no such file")
}

/// `ContentResolver.openFileDescriptor`; `None` when the provider gives none.
fn open_parcel<'local>(
    env: &mut Env<'local>,
    resolver: &JObject<'_>,
    document: &str,
    mode: &str,
) -> Result<Option<JObject<'local>>, Error> {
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
    Ok((!parcel.is_null()).then_some(parcel))
}

/// Closes a `ParcelFileDescriptor`, with an error for its provider unless the
/// document was written `whole`.
fn close_parcel(
    runtime: &Runtime,
    parcel: &Global<JObject<'static>>,
    whole: bool,
) -> io::Result<()> {
    runtime
        .with_env(|env, _| -> Result<(), Error> {
            if whole {
                env.call_method(parcel, jni_str!("close"), jni_sig!(() -> void), &[])?;
            } else {
                let message = env.new_string("the document was not written")?;
                env.call_method(
                    parcel,
                    jni_str!("closeWithError"),
                    jni_sig!((message: JString) -> void),
                    &[JValue::Object(&message)],
                )?;
            }
            Ok(())
        })
        .map_err(|error| {
            log::warn!("document not closed: {error}");
            io_error(error)
        })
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

/// A file over a duplicate of a descriptor that its `ParcelFileDescriptor`
/// still owns.
#[allow(
    unsafe_code,
    reason = "borrows the descriptor of an open ParcelFileDescriptor to duplicate it"
)]
fn duplicate(descriptor: RawFd) -> io::Result<File> {
    // SAFETY: `getFd` returns the descriptor of an open
    // `ParcelFileDescriptor`, which is referenced and not closed while it is
    // borrowed here.
    let borrowed = unsafe { BorrowedFd::borrow_raw(descriptor) };
    Ok(File::from(borrowed.try_clone_to_owned()?))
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

fn first_value(env: &mut Env<'_>, cursor: &JObject<'_>) -> Result<Option<String>, Error> {
    let found = env
        .call_method(
            cursor,
            jni_str!("moveToFirst"),
            jni_sig!(() -> boolean),
            &[],
        )?
        .z()?;
    if found {
        column(env, cursor, 0)
    } else {
        Ok(None)
    }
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

/// The entries of a children cursor with the columns identifier, display name
/// and MIME type. An entry's address is `prefix` and its encoded identifier.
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
            after(env, entries, |env| close(env, &cursor)).map(Some)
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
            let mime = first_value(env, &cursor);
            let mime = after(env, mime, |env| close(env, &cursor))?;
            Ok(mime.is_some_and(|mime| mime == DIRECTORY_MIME))
        })
        .unwrap_or(false)
    }

    fn display_name(&self, document: &str) -> io::Result<Option<String>> {
        with_resolver(self.runtime, |env, resolver| {
            let uri = parse(env, document)?;
            let cursor = query(env, resolver, &uri, &["_display_name"])?;
            if cursor.is_null() {
                return Ok(None);
            }
            let name = first_value(env, &cursor);
            after(env, name, |env| close(env, &cursor))
        })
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
        Ok(Box::new(self.open(document)?))
    }

    /// A provider may answer with a pipe, which cannot seek.
    fn file(&self, document: &str) -> io::Result<Option<File>> {
        let file = self.open(document)?;
        Ok(file.metadata()?.is_file().then_some(file))
    }

    fn writer(&self, document: &str) -> io::Result<Box<dyn Write + Send>> {
        Ok(Box::new(self.create_writer(document)?))
    }
}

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
