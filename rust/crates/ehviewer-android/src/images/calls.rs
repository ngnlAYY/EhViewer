//! `android.graphics.ImageDecoder` through JNI.

use jni::objects::{JByteArray, JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};

use super::{Bitmap, BitmapDecoder, Failure};
use crate::framework::after;
use crate::runtime::{Error, Runtime};

/// The thin Java class of the APK that sets the target of one decode.
const TARGET: &jni::strings::JNIStr = jni_str!("moe.tarsin.ehviewer.rust.ImageTarget");

/// `Throwable` class of a failed allocation.
const OUT_OF_MEMORY: &str = "java.lang.OutOfMemoryError";

/// `ImageDecoder.decodeBitmap` with a software `ARGB_8888` bitmap, reached
/// from any thread.
#[derive(Clone, Copy, Debug)]
pub struct ImageDecoderCalls {
    runtime: &'static Runtime,
}

impl ImageDecoderCalls {
    /// The decoder of the installed runtime.
    pub const fn new(runtime: &'static Runtime) -> Self {
        Self { runtime }
    }
}

impl BitmapDecoder for ImageDecoderCalls {
    fn decode(&self, source: &[u8], target_edge: u32) -> Result<Bitmap, Failure> {
        self.runtime
            .with_env(|env, _| decode(env, self.runtime, source, target_edge))
            .map_err(|error: Error| {
                if error.exception() == Some(OUT_OF_MEMORY) {
                    Failure::OutOfMemory
                } else {
                    Failure::Corrupt(error.to_string())
                }
            })
    }
}

/// Decodes `source` and copies the pixels of the bitmap; the bitmap is
/// recycled whatever happens after it exists.
fn decode(
    env: &mut Env<'_>,
    runtime: &Runtime,
    source: &[u8],
    target_edge: u32,
) -> Result<Bitmap, Error> {
    let bitmap = decode_bitmap(env, runtime, source, target_edge)?;
    let pixels = argb_pixels(env, &bitmap);
    after(env, pixels, |env| recycle(env, &bitmap))
}

/// `Bitmap.recycle`.
fn recycle(env: &mut Env<'_>, bitmap: &JObject<'_>) -> Result<(), Error> {
    env.call_method(bitmap, jni_str!("recycle"), jni_sig!(() -> void), &[])?;
    Ok(())
}

/// `ImageDecoder.decodeBitmap` of `source`; `ImageTarget` asks for the
/// software allocator, an unpremultiplied-not-required immutable bitmap in
/// sRGB and the sample size of `target_edge`.
fn decode_bitmap<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    source: &[u8],
    target_edge: u32,
) -> Result<JObject<'local>, Error> {
    let bytes = env.byte_array_from_slice(source)?;
    let buffer = wrap(env, &bytes)?;
    let image_source = env
        .call_static_method(
            jni_str!("android/graphics/ImageDecoder"),
            jni_str!("createSource"),
            jni_sig!((byte_buffer: java.nio.ByteBuffer) -> android.graphics.ImageDecoder::Source),
            &[JValue::Object(&buffer)],
        )?
        .l()?;
    let class = runtime.load_class(env, TARGET)?;
    let edge = i32::try_from(target_edge).unwrap_or(i32::MAX);
    let listener = env.new_object(&class, jni_sig!((edge: jint) -> void), &[JValue::Int(edge)])?;
    Ok(env
        .call_static_method(
            jni_str!("android/graphics/ImageDecoder"),
            jni_str!("decodeBitmap"),
            jni_sig!((source: android.graphics.ImageDecoder::Source, on_header_decoded_listener: android.graphics.ImageDecoder::OnHeaderDecodedListener) -> android.graphics.Bitmap),
            &[JValue::Object(&image_source), JValue::Object(&listener)],
        )?
        .l()?)
}

/// The pixels of `bitmap` as `ARGB_8888`, copied into a Rust buffer.
fn argb_pixels(env: &mut Env<'_>, bitmap: &JObject<'_>) -> Result<Bitmap, Error> {
    let config = env
        .call_method(
            bitmap,
            jni_str!("getConfig"),
            jni_sig!(() -> android.graphics.Bitmap::Config),
            &[],
        )?
        .l()?;
    let name = env
        .call_method(&config, jni_str!("name"), jni_sig!(() -> JString), &[])?
        .l()?;
    let name = env.cast_local::<JString<'_>>(name)?.try_to_string(env)?;
    if name == "ARGB_8888" {
        return copy_pixels(env, bitmap);
    }
    let argb = env.new_string("ARGB_8888")?;
    let target = env
        .call_static_method(
            jni_str!("android/graphics/Bitmap$Config"),
            jni_str!("valueOf"),
            jni_sig!((text: JString) -> android.graphics.Bitmap::Config),
            &[JValue::Object(&argb)],
        )?
        .l()?;
    let converted = env
        .call_method(
            bitmap,
            jni_str!("copy"),
            jni_sig!((config: android.graphics.Bitmap::Config, value: boolean) -> android.graphics.Bitmap),
            &[JValue::Object(&target), JValue::Bool(false)],
        )?
        .l()?;
    let pixels = copy_pixels(env, &converted);
    after(env, pixels, |env| recycle(env, &converted))
}

/// `Bitmap.copyPixelsToBuffer` of an `ARGB_8888` bitmap into a Java array.
fn copy_pixels(env: &mut Env<'_>, bitmap: &JObject<'_>) -> Result<Bitmap, Error> {
    let width = env
        .call_method(bitmap, jni_str!("getWidth"), jni_sig!(() -> jint), &[])?
        .i()?;
    let height = env
        .call_method(bitmap, jni_str!("getHeight"), jni_sig!(() -> jint), &[])?
        .i()?;
    let (width, height) = (
        u32::try_from(width).unwrap_or(0),
        u32::try_from(height).unwrap_or(0),
    );
    let length = width as usize * height as usize * 4;
    let array = env.new_byte_array(length)?;
    let buffer = wrap(env, &array)?;
    env.call_method(
        bitmap,
        jni_str!("copyPixelsToBuffer"),
        jni_sig!((buffer: java.nio.Buffer) -> void),
        &[JValue::Object(&buffer)],
    )?;
    Ok(Bitmap {
        width,
        height,
        rgba: env.convert_byte_array(&array)?,
    })
}

/// `ByteBuffer.wrap(array)`.
fn wrap<'local>(env: &mut Env<'local>, array: &JByteArray<'_>) -> Result<JObject<'local>, Error> {
    Ok(env
        .call_static_method(
            jni_str!("java/nio/ByteBuffer"),
            jni_str!("wrap"),
            jni_sig!((values: jbyte[]) -> java.nio.ByteBuffer),
            &[JValue::Object(array)],
        )?
        .l()?)
}
